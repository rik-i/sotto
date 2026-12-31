//! TinyASR model manifest, verification, and first-launch download.
//!
//! The canonical manifest lives at the repository root [`models/manifest.json`]; this
//! module embeds it so the app and tests share one source of truth.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::recognition::{Recognizer, RecognitionError};

/// JSON manifest shipped with the repository (`models/manifest.json`).
pub const EMBEDDED_MANIFEST_JSON: &str = include_str!("../../../models/manifest.json");

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModelTransport {
    #[default]
    Raw,
    Gzip,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ModelManifest {
    pub revision: String,
    pub base_url: String,
    #[serde(default)]
    pub transport: ModelTransport,
    pub files: Vec<ModelFileEntry>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct ModelFileEntry {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

impl ModelManifest {
    pub fn parse(json: &str) -> Result<ModelManifest, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn embedded() -> ModelManifest {
        ModelManifest::parse(EMBEDDED_MANIFEST_JSON).expect("embedded manifest is valid JSON")
    }

    pub fn url_for(&self, entry: &ModelFileEntry) -> String {
        let leaf = match self.transport {
            ModelTransport::Raw => entry.name.clone(),
            ModelTransport::Gzip => format!("{}.gz", entry.name),
        };
        format!("{}{}", self.base_url, leaf)
    }
}

/// Progress while syncing models to disk and loading the recognizer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelSyncPhase {
    Downloading,
    Verifying,
    Loading,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelSyncProgress {
    pub phase: ModelSyncPhase,
    pub file_index: usize,
    pub file_count: usize,
    pub file_name: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

/// Something went wrong acquiring or loading models.
#[derive(Debug)]
pub enum ModelSyncError {
    Manifest(String),
    Download { url: String, source: String },
    Verify { file: String, detail: String },
    Load(RecognitionError),
    Io { path: PathBuf, source: io::Error },
}

impl fmt::Display for ModelSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelSyncError::Manifest(msg) => write!(f, "invalid manifest: {msg}"),
            ModelSyncError::Download { url, source } => write!(f, "download failed for {url}: {source}"),
            ModelSyncError::Verify { file, detail } => write!(f, "verification failed for {file}: {detail}"),
            ModelSyncError::Load(err) => write!(f, "{err}"),
            ModelSyncError::Io { path, source } => write!(f, "I/O error at {}: {source}", path.display()),
        }
    }
}

impl std::error::Error for ModelSyncError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            ModelSyncError::Load(err) => Some(err),
            ModelSyncError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Returns true when every manifest file in `models_dir` matches size and SHA-256.
pub fn models_match_manifest(models_dir: &Path, manifest: &ModelManifest) -> Result<bool, io::Error> {
    for entry in &manifest.files {
        let path = models_dir.join(&entry.name);
        if !path.is_file() {
            return Ok(false);
        }
        let meta = fs::metadata(&path)?;
        if meta.len() != entry.size {
            return Ok(false);
        }
        let hash = hash_file_hex(&path)?;
        if !hash.eq_ignore_ascii_case(&entry.sha256) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn hash_file_hex(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hex_encode(hasher.finalize().as_slice()))
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0xf) as usize] as char);
    }
    out
}

fn report(progress: &mut impl FnMut(ModelSyncProgress), update: ModelSyncProgress) {
    progress(update);
}

/// Ensures models on disk match the manifest, downloading into a staging directory when needed,
/// then loads the recognizer exactly once for the caller.
pub fn ensure_models(
    models_dir: &Path,
    manifest: &ModelManifest,
    on_progress: impl FnMut(ModelSyncProgress),
) -> Result<Recognizer, ModelSyncError> {
    ensure_models_with(models_dir, manifest, false, on_progress)
}

/// Same as [`ensure_models`], but `force_redownload` deletes matching files and fetches them again.
pub fn ensure_models_with(
    models_dir: &Path,
    manifest: &ModelManifest,
    force_redownload: bool,
    mut on_progress: impl FnMut(ModelSyncProgress),
) -> Result<Recognizer, ModelSyncError> {
    if force_redownload {
        for entry in &manifest.files {
            let path = models_dir.join(&entry.name);
            if path.exists() {
                fs::remove_file(&path).map_err(|source| ModelSyncError::Io {
                    path: path.clone(),
                    source,
                })?;
            }
        }
    } else if models_match_manifest(models_dir, manifest).map_err(|source| ModelSyncError::Io {
        path: models_dir.to_owned(),
        source,
    })? {
        report(&mut on_progress, ModelSyncProgress {
            phase: ModelSyncPhase::Loading,
            file_index: 0,
            file_count: manifest.files.len(),
            file_name: String::new(),
            bytes_done: 0,
            bytes_total: 0,
        });
        return Recognizer::load(models_dir).map_err(ModelSyncError::Load);
    }

    let staging_parent = models_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| models_dir.to_owned());
    let staging = staging_parent.join(format!(
        "model-staging-{}",
        std::process::id()
    ));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    fs::create_dir_all(&staging).map_err(|source| ModelSyncError::Io {
        path: staging.clone(),
        source,
    })?;

    let result = (|| {
        for (index, entry) in manifest.files.iter().enumerate() {
            let dest = staging.join(&entry.name);
            let url = manifest.url_for(entry);
            download_file(
                &url,
                &dest,
                manifest.transport,
                entry.size,
                |done, total| {
                    report(&mut on_progress, ModelSyncProgress {
                        phase: ModelSyncPhase::Downloading,
                        file_index: index,
                        file_count: manifest.files.len(),
                        file_name: entry.name.clone(),
                        bytes_done: done,
                        bytes_total: total,
                    });
                },
            )?;
        }

        for (index, entry) in manifest.files.iter().enumerate() {
            let path = staging.join(&entry.name);
            report(&mut on_progress, ModelSyncProgress {
                phase: ModelSyncPhase::Verifying,
                file_index: index,
                file_count: manifest.files.len(),
                file_name: entry.name.clone(),
                bytes_done: 0,
                bytes_total: entry.size,
            });
            verify_file(&path, entry)?;
        }

        fs::create_dir_all(models_dir).map_err(|source| ModelSyncError::Io {
            path: models_dir.to_owned(),
            source,
        })?;
        for entry in &manifest.files {
            let from = staging.join(&entry.name);
            let final_path = models_dir.join(&entry.name);
            let part_path = models_dir.join(format!("{}.part", entry.name));
            if part_path.exists() {
                let _ = fs::remove_file(&part_path);
            }
            fs::rename(&from, &part_path).map_err(|source| ModelSyncError::Io {
                path: part_path.clone(),
                source,
            })?;
            fs::rename(&part_path, &final_path).map_err(|source| ModelSyncError::Io {
                path: final_path.clone(),
                source,
            })?;
        }

        report(&mut on_progress, ModelSyncProgress {
            phase: ModelSyncPhase::Loading,
            file_index: 0,
            file_count: manifest.files.len(),
            file_name: String::new(),
            bytes_done: 0,
            bytes_total: 0,
        });
        Recognizer::load(models_dir).map_err(ModelSyncError::Load)
    })();

    let _ = fs::remove_dir_all(&staging);
    result
}

fn verify_file(path: &Path, entry: &ModelFileEntry) -> Result<(), ModelSyncError> {
    let meta = fs::metadata(path).map_err(|source| ModelSyncError::Io {
        path: path.to_owned(),
        source,
    })?;
    if meta.len() != entry.size {
        return Err(ModelSyncError::Verify {
            file: entry.name.clone(),
            detail: format!("expected size {}, got {}", entry.size, meta.len()),
        });
    }
    let hash = hash_file_hex(path).map_err(|source| ModelSyncError::Io {
        path: path.to_owned(),
        source,
    })?;
    if !hash.eq_ignore_ascii_case(&entry.sha256) {
        return Err(ModelSyncError::Verify {
            file: entry.name.clone(),
            detail: format!("expected sha256 {}, got {hash}", entry.sha256),
        });
    }
    Ok(())
}

fn download_file(
    url: &str,
    dest: &Path,
    transport: ModelTransport,
    expected_size: u64,
    mut on_bytes: impl FnMut(u64, u64),
) -> Result<(), ModelSyncError> {
    let response = ureq::get(url)
        .call()
        .map_err(|err| ModelSyncError::Download {
            url: url.to_owned(),
            source: err.to_string(),
        })?;
    let status = response.status();
    if !(200..300).contains(&status) {
        return Err(ModelSyncError::Download {
            url: url.to_owned(),
            source: format!("HTTP status {status}"),
        });
    }

    let mut file = File::create(dest).map_err(|source| ModelSyncError::Io {
        path: dest.to_owned(),
        source,
    })?;

    let done = match transport {
        ModelTransport::Raw => {
            let mut reader = response.into_reader();
            write_stream_to_file(
                url,
                dest,
                &mut reader,
                &mut file,
                expected_size,
                &mut on_bytes,
            )?
        }
        ModelTransport::Gzip => {
            let mut reader = GzDecoder::new(response.into_reader());
            write_stream_to_file(
                url,
                dest,
                &mut reader,
                &mut file,
                expected_size,
                &mut on_bytes,
            )?
        }
    };

    if done != expected_size {
        return Err(ModelSyncError::Verify {
            file: dest
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("model")
                .to_owned(),
            detail: format!("expected size {expected_size}, got {done} after decode"),
        });
    }
    Ok(())
}

fn write_stream_to_file(
    url: &str,
    dest: &Path,
    reader: &mut dyn Read,
    file: &mut File,
    expected_size: u64,
    on_bytes: &mut impl FnMut(u64, u64),
) -> Result<u64, ModelSyncError> {
    let mut buf = [0u8; 64 * 1024];
    let mut done = 0u64;
    on_bytes(done, expected_size);
    loop {
        let read = reader.read(&mut buf).map_err(|source| ModelSyncError::Download {
            url: url.to_owned(),
            source: source.to_string(),
        })?;
        if read == 0 {
            break;
        }
        file.write_all(&buf[..read]).map_err(|source| ModelSyncError::Io {
            path: dest.to_owned(),
            source,
        })?;
        done += read as u64;
        on_bytes(done.min(expected_size), expected_size);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn tiny_manifest(base_url: &str, payload: &[u8], name: &str) -> ModelManifest {
        let hash = {
            let mut hasher = Sha256::new();
            hasher.update(payload);
            hex_encode(hasher.finalize().as_slice())
        };
        ModelManifest {
            revision: "test".to_owned(),
            base_url: base_url.to_owned(),
            transport: ModelTransport::Raw,
            files: vec![ModelFileEntry {
                name: name.to_owned(),
                size: payload.len() as u64,
                sha256: hash,
            }],
        }
    }

    fn temp_dir(label: &str) -> PathBuf {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir().join(format!("sotto-models-{label}-{n}"))
    }

    #[test]
    fn embedded_manifest_lists_the_three_recognition_files() {
        let manifest = ModelManifest::embedded();
        assert_eq!(manifest.transport, ModelTransport::Gzip);
        let names: Vec<_> = manifest.files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(
            names,
            [
                crate::recognition::ASR_FILE,
                crate::recognition::VAD_FILE,
                crate::recognition::LID_FILE,
            ]
        );
    }

    #[test]
    fn models_match_manifest_detects_size_and_hash_mismatch() {
        let dir = temp_dir("match");
        fs::create_dir_all(&dir).unwrap();
        let payload = b"hello-model";
        let manifest = tiny_manifest("http://example.invalid/", payload, "test.bin");
        assert!(!models_match_manifest(&dir, &manifest).unwrap());

        let path = dir.join("test.bin");
        fs::write(&path, payload).unwrap();
        assert!(models_match_manifest(&dir, &manifest).unwrap());

        fs::write(&path, b"truncated").unwrap();
        assert!(!models_match_manifest(&dir, &manifest).unwrap());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn ensure_models_downloads_from_local_server_then_fails_model_load_for_fake_bytes() {
        let payload = b"x";
        let dir = temp_dir("http");
        fs::create_dir_all(&dir).unwrap();
        let models_dir = dir.join("models");
        fs::create_dir_all(&models_dir).unwrap();

        let hits = Arc::new(Mutex::new(0u32));
        let hits_thread = Arc::clone(&hits);
        let data = payload.to_vec();
        let server = tiny_http::Server::http("127.0.0.1:0").expect("bind");
        let base = format!("http://{}/", server.server_addr());
        let manifest = tiny_manifest(&base, payload, "not-a-real-model.bin");

        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                *hits_thread.lock().unwrap() += 1;
                let response = tiny_http::Response::from_data(data.clone()).with_status_code(200);
                let _ = request.respond(response);
            }
        });

        let progress = Arc::new(Mutex::new(Vec::new()));
        let progress_thread = Arc::clone(&progress);
        let result = ensure_models(&models_dir, &manifest, move |p| {
            progress_thread.lock().unwrap().push(p);
        });
        assert!(matches!(result, Err(ModelSyncError::Load(_))));
        assert_eq!(*hits.lock().unwrap(), 1);
        let on_disk = models_dir.join("not-a-real-model.bin");
        assert!(on_disk.is_file());
        assert_eq!(fs::read(&on_disk).unwrap(), payload);
        assert!(progress
            .lock()
            .unwrap()
            .iter()
            .any(|p| p.phase == ModelSyncPhase::Downloading));

        let mut bad_manifest = manifest.clone();
        bad_manifest.files[0].sha256 = "00".repeat(32);
        let result2 = ensure_models(&models_dir, &bad_manifest, |_| {});
        assert!(matches!(
            result2,
            Err(ModelSyncError::Verify { .. }) | Err(ModelSyncError::Download { .. })
        ));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn verification_failure_does_not_touch_models_dir() {
        let dir = temp_dir("verify-fail");
        let models_dir = dir.join("models");
        fs::create_dir_all(&models_dir).unwrap();
        let good = b"ok";
        let bad_manifest = tiny_manifest("http://127.0.0.1:9/", b"will-not-be-used", "missing.bin");

        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", server.server_addr());
        let mut manifest = bad_manifest;
        manifest.base_url = base;
        manifest.files[0].sha256 = "00".repeat(32);

        std::thread::spawn(move || {
            if let Ok(Some(request)) = server.recv_timeout(Duration::from_secs(2)) {
                let _ = request.respond(tiny_http::Response::from_data(good.to_vec()));
            }
        });

        let result = ensure_models(&models_dir, &manifest, |_| {});
        assert!(matches!(result, Err(ModelSyncError::Verify { .. })));
        assert!(fs::read_dir(&models_dir).unwrap().next().is_none());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn force_redownload_fetches_again_even_when_hashes_match() {
        let payload = b"x";
        let dir = temp_dir("force");
        let models_dir = dir.join("models");
        fs::create_dir_all(&models_dir).unwrap();

        let hits = Arc::new(Mutex::new(0u32));
        let hits_thread = Arc::clone(&hits);
        let data = payload.to_vec();
        let server = tiny_http::Server::http("127.0.0.1:0").expect("bind");
        let base = format!("http://{}/", server.server_addr());
        let manifest = tiny_manifest(&base, payload, "not-a-real-model.bin");

        std::thread::spawn(move || {
            for request in server.incoming_requests() {
                *hits_thread.lock().unwrap() += 1;
                let response = tiny_http::Response::from_data(data.clone()).with_status_code(200);
                let _ = request.respond(response);
            }
        });

        let first = ensure_models(&models_dir, &manifest, |_| {});
        assert!(matches!(first, Err(ModelSyncError::Load(_))));
        assert_eq!(*hits.lock().unwrap(), 1);

        let second = ensure_models_with(&models_dir, &manifest, true, |_| {});
        assert!(matches!(second, Err(ModelSyncError::Load(_))));
        assert_eq!(*hits.lock().unwrap(), 2);

        let _ = fs::remove_dir_all(dir);
    }
}