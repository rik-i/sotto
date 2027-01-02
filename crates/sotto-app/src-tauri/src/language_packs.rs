//! Recognition language packs: which are installed on disk, downloading a missing pack
//! with progress, and switching the recognition language once the pack is ready.

use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sotto_core::language::{Language, LanguageMode};
use sotto_core::models::{self, ModelManifest, ModelSyncError, ModelSyncPhase, ModelSyncProgress};
use sotto_core::paths;
use sotto_core::recognition::ASR_FILE;
use sotto_core::settings::SettingsStore;
use sotto_core::strings::text;
use tauri::{AppHandle, Emitter, Manager};

use crate::{shell_report, ShellState, StatusState, SETTINGS_WINDOW, STATUS_WINDOW};

/// A download in flight, keyed by pack file name.
struct PackDownload {
    cancel: Arc<AtomicBool>,
}

/// Packs with a download in flight.
pub struct PackDownloads(Mutex<HashMap<&'static str, PackDownload>>);

impl PackDownloads {
    pub fn new() -> PackDownloads {
        PackDownloads(Mutex::new(HashMap::new()))
    }
}

/// Whether the pack file of `language` is being downloaded right now.
pub(crate) fn pack_downloading(app: &AppHandle, language: Language) -> bool {
    app.state::<PackDownloads>()
        .0
        .lock()
        .expect("pack downloads")
        .contains_key(language.pack())
}

/// Pack file names with a download in flight, sorted.
pub(crate) fn downloading_packs(app: &AppHandle) -> Vec<&'static str> {
    let mut packs: Vec<&'static str> = app
        .state::<PackDownloads>()
        .0
        .lock()
        .expect("pack downloads")
        .keys()
        .copied()
        .collect();
    packs.sort_unstable();
    packs
}

/// Cancels every download in flight; the downloads finish as cancelled and install nothing.
pub(crate) fn cancel_downloads(app: &AppHandle) {
    let downloads = app.state::<PackDownloads>();
    let flags: Vec<Arc<AtomicBool>> = downloads
        .0
        .lock()
        .expect("pack downloads")
        .values()
        .map(|download| Arc::clone(&download.cancel))
        .collect();
    for flag in &flags {
        flag.store(true, Ordering::SeqCst);
    }
    log::info!("language pack downloads: cancel requested for {} pack(s)", flags.len());
}

/// Progress event payload for the settings window (`language-pack-progress`).
#[derive(Clone, Serialize)]
struct PackProgress {
    language: &'static str,
    phase: &'static str,
    done: u64,
    total: u64,
}

/// The pack file names installed on disk (complete files only), in catalog order.
pub(crate) fn installed_pack_names() -> Vec<&'static str> {
    let Some(dir) = paths::effective_models_dir() else {
        return Vec::new();
    };
    let manifest = ModelManifest::embedded();
    let mut packs: Vec<&'static str> = Vec::new();
    for language in Language::ALL {
        let pack = language.pack();
        if packs.contains(&pack) {
            continue;
        }
        if models::pack_installed(&dir, &manifest, pack) {
            packs.push(pack);
        }
    }
    packs
}

pub(crate) fn pack_installed(language: Language) -> bool {
    let Some(dir) = paths::effective_models_dir() else {
        return false;
    };
    models::pack_installed(&dir, &ModelManifest::embedded(), language.pack())
}

/// Switches the recognition language, saves it, and records it among the recent languages.
pub(crate) fn apply_language(app: &AppHandle, mode: LanguageMode) -> Result<(), String> {
    let mut settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    settings.language = mode;
    if let LanguageMode::Fixed(language) = mode {
        settings.remember_language(language);
    }
    let store = SettingsStore::for_app().ok_or_else(|| "no settings path".to_owned())?;
    store.save(&settings).map_err(|e| e.to_string())?;
    {
        let state = app.state::<Mutex<ShellState>>();
        state.lock().expect("shell").recognition_language = mode;
    }
    crate::refresh_all_windows(app);
    crate::tray_menu::sync_tray_from_app(app);
    Ok(())
}

/// Chooses a language: applies it right away when its pack is installed, otherwise starts
/// downloading the pack and switches only after it is downloaded and verified.
pub(crate) fn request_language(app: &AppHandle, language: Language) -> Result<(), String> {
    if pack_installed(language) {
        return apply_language(app, LanguageMode::Fixed(language));
    }
    start_download(app, language, true);
    Ok(())
}

/// Starts downloading the pack of `language`; `apply` switches to the language once it is
/// installed (and the user has not picked another language in the meantime).
pub(crate) fn start_download(app: &AppHandle, language: Language, apply: bool) {
    let cancel = Arc::new(AtomicBool::new(false));
    // Remember the current choice: if the user picks another language while the pack is
    // downloading, the finished download must not override it.
    let baseline = SettingsStore::for_app()
        .map(|s| s.load().language)
        .unwrap_or(LanguageMode::DEFAULT);
    {
        let downloads_state = app.state::<PackDownloads>();
        let mut downloads = downloads_state.0.lock().expect("pack downloads");
        if downloads.contains_key(language.pack()) {
            log::info!("language pack already downloading: pack={}", language.pack());
            return;
        }
        downloads.insert(
            language.pack(),
            PackDownload {
                cancel: Arc::clone(&cancel),
            },
        );
    }
    let ui = shell_report::ui_language(app);
    update_shell(app, |shell| {
        shell.status = StatusState::Downloading;
        shell.error = None;
        shell.show_retry = false;
        shell.partial = text(ui, "settings.language.downloading").to_owned();
    });
    refresh_status_window(app);
    crate::tray_menu::sync_tray_from_app(app);

    let worker_app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("sotto-pack-download".to_owned())
        .spawn(move || {
            let result = download_blocking(&worker_app, language, &cancel);
            let runner = worker_app.clone();
            let done_app = worker_app.clone();
            let _ = runner.run_on_main_thread(move || {
                finish_download(&done_app, language, apply, baseline, result);
            });
        });
    if let Err(err) = spawned {
        log::error!("spawn language pack download: {err}");
        app.state::<PackDownloads>()
            .0
            .lock()
            .expect("pack downloads")
            .remove(language.pack());
        update_shell(app, |shell| {
            shell.status = StatusState::Idle;
            shell.partial.clear();
        });
        emit_progress(app, language, "error", 0, 0);
        refresh_status_window(app);
    }
}

fn download_blocking(
    app: &AppHandle,
    language: Language,
    cancel: &AtomicBool,
) -> Result<(), ModelSyncError> {
    let models_dir = paths::effective_models_dir().ok_or_else(|| ModelSyncError::Io {
        path: PathBuf::from("models"),
        source: io::Error::new(io::ErrorKind::NotFound, "no models directory"),
    })?;
    let manifest = ModelManifest::embedded();
    let pack = language.pack();
    log::info!(
        "language pack download started: language={} pack={pack}",
        language.code()
    );
    models::ensure_pack_with_cancel(
        &models_dir,
        &manifest,
        pack,
        |progress: ModelSyncProgress| {
        let phase = match progress.phase {
            ModelSyncPhase::Downloading => "downloading",
            ModelSyncPhase::Verifying => "verifying",
            ModelSyncPhase::Loading => "loading",
        };
        let done = progress.bytes_done;
        let total = progress.bytes_total;
        let file_name = progress.file_name;
        let runner = app.clone();
        let ui_app = app.clone();
        let _ = runner.run_on_main_thread(move || {
            emit_progress(&ui_app, language, phase, done, total);
            update_shell(&ui_app, |shell| {
                shell.error = None;
                shell.show_retry = false;
                shell.status = match phase {
                    "verifying" => StatusState::Verifying,
                    _ => StatusState::Downloading,
                };
                shell.partial = if phase == "verifying" {
                    file_name
                } else {
                    format!("{}  {} / {}", file_name, format_mb(done), format_mb(total))
                };
            });
            refresh_status_window(&ui_app);
        });
        },
        || cancel.load(Ordering::SeqCst),
    )
}

fn finish_download(
    app: &AppHandle,
    language: Language,
    apply: bool,
    baseline: LanguageMode,
    result: Result<(), ModelSyncError>,
) {
    app.state::<PackDownloads>()
        .0
        .lock()
        .expect("pack downloads")
        .remove(language.pack());
    match result {
        Ok(()) => {
            log::info!(
                "language pack installed: language={} pack={}",
                language.code(),
                language.pack()
            );
            update_shell(app, |shell| {
                shell.status = StatusState::Idle;
                shell.partial.clear();
                shell.error = None;
                shell.show_retry = false;
            });
            if apply {
                let current = SettingsStore::for_app()
                    .map(|s| s.load().language)
                    .unwrap_or(LanguageMode::DEFAULT);
                if current == baseline {
                    if let Err(err) = apply_language(app, LanguageMode::Fixed(language)) {
                        log::warn!("apply language after pack download: {err}");
                    }
                } else {
                    log::info!(
                        "language pack ready, keeping the newer choice {current}: language={}",
                        language.code()
                    );
                }
            }
            emit_progress(app, language, "done", 0, 0);
        }
        Err(ModelSyncError::Cancelled) => {
            log::info!(
                "language pack download cancelled: language={} pack={}",
                language.code(),
                language.pack()
            );
            update_shell(app, |shell| {
                shell.status = StatusState::Idle;
                shell.partial.clear();
            });
            emit_progress(app, language, "cancelled", 0, 0);
        }
        Err(err) => {
            log::error!(
                "language pack download failed: language={} pack={}: {err}",
                language.code(),
                language.pack()
            );
            let ui = shell_report::ui_language(app);
            update_shell(app, |shell| {
                shell.status = StatusState::Idle;
                shell.partial.clear();
            });
            shell_report::enter_error(
                app,
                text(ui, "settings.language.download_failed").to_owned(),
                false,
            );
            emit_progress(app, language, "error", 0, 0);
        }
    }
    refresh_status_window(app);
    crate::refresh_all_windows(app);
    crate::tray_menu::sync_tray_from_app(app);
}

fn emit_progress(app: &AppHandle, language: Language, phase: &'static str, done: u64, total: u64) {
    let payload = PackProgress {
        language: language.code(),
        phase,
        done,
        total,
    };
    let _ = app.emit_to(SETTINGS_WINDOW, "language-pack-progress", payload);
}

fn refresh_status_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STATUS_WINDOW) {
        let _ = window.emit("status-refresh", ());
    }
}

fn update_shell(app: &AppHandle, update: impl FnOnce(&mut ShellState)) {
    let state = app.state::<Mutex<ShellState>>();
    let mut shell = state.lock().expect("shell state");
    let from = shell.status;
    update(&mut shell);
    shell_report::log_status_change(from, shell.status);
}

fn format_mb(n: u64) -> String {
    format!("{:.1} MB", n as f64 / 1_000_000.0)
}

/// Downloads the pack of `language` if needed; with `apply` (the default) the language is
/// also switched once the pack is installed.
#[tauri::command]
pub(crate) fn download_language_pack(
    app: AppHandle,
    language: String,
    apply: Option<bool>,
) -> Result<(), String> {
    let mode = LanguageMode::parse(&language).map_err(|e| e.to_string())?;
    let LanguageMode::Fixed(lang) = mode else {
        return apply_language(&app, LanguageMode::Auto);
    };
    if apply.unwrap_or(true) {
        return request_language(&app, lang);
    }
    if !pack_installed(lang) {
        start_download(&app, lang, false);
    }
    Ok(())
}

/// Deletes an installed language pack from disk and drops its cached models.
///
/// The core pack (`en-ru-uk`) and the pack of the current recognition language are never
/// deleted; a pack with a download in flight cannot be deleted either.
#[tauri::command]
pub(crate) fn delete_language_pack(app: AppHandle, language: String) -> Result<(), String> {
    let mode = LanguageMode::parse(&language).map_err(|e| e.to_string())?;
    let LanguageMode::Fixed(language) = mode else {
        return Err("automatic detection is not a pack".to_owned());
    };
    delete_pack(&app, language)
}

fn delete_pack(app: &AppHandle, language: Language) -> Result<(), String> {
    let pack = language.pack();
    if pack == ASR_FILE {
        log::warn!("delete language pack: refused for the core pack {pack}");
        return Err("the core pack cannot be deleted".to_owned());
    }
    let current = SettingsStore::for_app()
        .map(|s| s.load().language)
        .unwrap_or(LanguageMode::DEFAULT);
    if let LanguageMode::Fixed(current_lang) = current
        && current_lang.pack() == pack
    {
        log::warn!("delete language pack: {pack} is used by the current language {}", current_lang.code());
        return Err("the pack is used by the current recognition language".to_owned());
    }
    if pack_downloading(app, language) {
        return Err("the pack is downloading".to_owned());
    }
    let models_dir = paths::effective_models_dir()
        .ok_or_else(|| "no models directory".to_owned())?;
    let path = models_dir.join(pack);
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => {
            log::error!("delete language pack: cannot remove {}: {err}", path.display());
            return Err(err.to_string());
        }
    }
    let part = models_dir.join(format!("{pack}.part"));
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    if let Some(recognizer) = app
        .state::<crate::models_worker::RecognizerSlot>()
        .0
        .lock()
        .expect("recognizer")
        .clone()
    {
        let unloaded = recognizer.unload_pack(pack);
        log::info!("delete language pack: {pack} (cached models unloaded: {unloaded})");
    }
    if let Some(mut settings) = SettingsStore::for_app().map(|s| s.load()) {
        let before = settings.recent_languages.len();
        settings.recent_languages.retain(|code| {
            Language::from_code(code).is_some_and(|lang| lang.pack() != pack)
        });
        if settings.recent_languages.len() != before
            && let Some(store) = SettingsStore::for_app()
        {
            let _ = store.save(&settings);
        }
    }
    log::info!("language pack deleted: pack={pack} language={}", language.code());
    crate::refresh_all_windows(app);
    crate::tray_menu::sync_tray_from_app(app);
    Ok(())
}

/// Cancels the pack download for `language` (or every download when `language` is omitted).
#[tauri::command]
pub(crate) fn cancel_language_pack_download(app: AppHandle, language: Option<String>) -> Result<(), String> {
    let Some(language) = language else {
        cancel_downloads(&app);
        return Ok(());
    };
    let mode = LanguageMode::parse(&language).map_err(|e| e.to_string())?;
    let LanguageMode::Fixed(lang) = mode else {
        return Ok(());
    };
    let downloads = app.state::<PackDownloads>();
    if let Some(download) = downloads.0.lock().expect("pack downloads").get(lang.pack()) {
        download.cancel.store(true, Ordering::SeqCst);
        log::info!("language pack download cancel requested: language={}", lang.code());
    }
    Ok(())
}
