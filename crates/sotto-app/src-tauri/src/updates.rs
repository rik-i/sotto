//! In-app updates: check the release endpoint, download, verify and install.

use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Error as UpdaterError, UpdaterExt};

pub(crate) const DOWNLOAD_PAGE_URL: &str = "https://github.com/rik-i/sotto/releases/latest";

#[derive(Serialize, Clone)]
pub(crate) struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub body: Option<String>,
}

#[derive(Serialize, Clone)]
struct UpdateProgress {
    chunk: usize,
    total: Option<u64>,
    percent: Option<f64>,
}

/// A user-facing update failure: `kind` selects the localized message in the UI,
/// `message` keeps the raw details for logs and fallback display.
#[derive(Serialize, Clone, Debug)]
pub(crate) struct UpdateError {
    pub kind: &'static str,
    pub message: String,
}

impl UpdateError {
    pub(crate) fn new(kind: &'static str, message: String) -> Self {
        UpdateError { kind, message }
    }
}

/// Maps an updater error to a kind the settings UI can localize:
/// `network`, `signature`, `permission` or `other`.
pub(crate) fn classify(err: &UpdaterError) -> &'static str {
    use UpdaterError::*;
    match err {
        Reqwest(_) | Network(_) | ReleaseNotFound => "network",
        Minisign(_) | Base64(_) | SignatureUtf8(_) | SignedVersionMismatch { .. }
        | MissingSignedVersion => "signature",
        AuthenticationFailed | DebInstallFailed | PackageInstallFailed => "permission",
        Io(io) if io.kind() == std::io::ErrorKind::PermissionDenied => "permission",
        _ => "other",
    }
}

fn to_update_error(err: UpdaterError) -> UpdateError {
    let kind = classify(&err);
    log::warn!("update: {kind} error: {err}");
    UpdateError::new(kind, err.to_string())
}

fn progress_percent(chunk: usize, total: Option<u64>) -> Option<f64> {
    let total = total?;
    if total == 0 {
        return None;
    }
    Some(((chunk as f64 / total as f64) * 100.0).clamp(0.0, 100.0))
}

#[tauri::command]
pub(crate) async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, UpdateError> {
    let updater = app.updater().map_err(to_update_error)?;
    match updater.check().await {
        Ok(Some(update)) => {
            log::info!(
                "update: available {} (current {})",
                update.version,
                update.current_version
            );
            Ok(Some(UpdateInfo {
                version: update.version.clone(),
                current_version: update.current_version.clone(),
                body: update.body.clone(),
            }))
        }
        Ok(None) => {
            log::info!("update: up to date");
            Ok(None)
        }
        Err(err) => Err(to_update_error(err)),
    }
}

#[tauri::command]
pub(crate) async fn install_update(app: AppHandle) -> Result<(), UpdateError> {
    let updater = app.updater().map_err(to_update_error)?;
    let Some(update) = updater.check().await.map_err(to_update_error)? else {
        return Ok(());
    };
    log::info!("update: downloading {}", update.version);
    let progress_app = app.clone();
    let mut last_log = Instant::now();
    update
        .download_and_install(
            move |chunk, total| {
                let percent = progress_percent(chunk, total);
                let _ = progress_app.emit(
                    "update-progress",
                    UpdateProgress {
                        chunk,
                        total,
                        percent,
                    },
                );
                if last_log.elapsed() >= Duration::from_secs(2) {
                    last_log = Instant::now();
                    log::info!("update: downloaded {} of {:?} bytes", chunk, total);
                }
            },
            || log::info!("update: download finished"),
        )
        .await
        .map_err(to_update_error)?;
    log::info!("update: installed, restarting");
    app.restart();
}

/// Opens the release page in the browser — the manual fallback when the in-app
/// installer cannot proceed (no network, failed signature, missing privileges).
#[tauri::command]
pub(crate) fn open_update_download_page(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(DOWNLOAD_PAGE_URL, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_is_none_without_total_and_clamped() {
        assert_eq!(progress_percent(10, None), None);
        assert_eq!(progress_percent(10, Some(0)), None);
        assert_eq!(progress_percent(0, Some(100)), Some(0.0));
        assert_eq!(progress_percent(50, Some(100)), Some(50.0));
        assert_eq!(progress_percent(150, Some(100)), Some(100.0));
    }

    #[test]
    fn signature_errors_are_classified() {
        assert_eq!(
            classify(&UpdaterError::MissingSignedVersion),
            "signature"
        );
        assert_eq!(
            classify(&UpdaterError::SignedVersionMismatch {
                signed: "1.0.0".into(),
                announced: "1.0.1".into(),
            }),
            "signature"
        );
        assert_eq!(classify(&UpdaterError::SignatureUtf8("x".into())), "signature");
    }

    #[test]
    fn network_and_permission_errors_are_classified() {
        assert_eq!(classify(&UpdaterError::Network("boom".into())), "network");
        assert_eq!(classify(&UpdaterError::ReleaseNotFound), "network");
        assert_eq!(classify(&UpdaterError::AuthenticationFailed), "permission");
        assert_eq!(classify(&UpdaterError::DebInstallFailed), "permission");
        assert_eq!(classify(&UpdaterError::PackageInstallFailed), "permission");
        assert_eq!(
            classify(&UpdaterError::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "denied"
            ))),
            "permission"
        );
        assert_eq!(
            classify(&UpdaterError::Io(std::io::Error::other("disk"))),
            "other"
        );
        assert_eq!(classify(&UpdaterError::UnsupportedArch), "other");
    }
}
