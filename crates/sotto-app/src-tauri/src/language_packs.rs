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
use sotto_core::settings::SettingsStore;
use sotto_core::strings::text;
use tauri::{AppHandle, Emitter, Manager};

use crate::{shell_report, ShellState, StatusState, SETTINGS_WINDOW, STATUS_WINDOW};

/// Packs with a download in flight, keyed by pack file name; the flag cancels the download.
pub struct PackDownloads(Mutex<HashMap<&'static str, Arc<AtomicBool>>>);

impl PackDownloads {
    pub fn new() -> PackDownloads {
        PackDownloads(Mutex::new(HashMap::new()))
    }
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
    start_download(app, language);
    Ok(())
}

/// Pack file names with a download in flight, in no particular order.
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

/// Cancels every download in flight; the downloads finish with [`ModelSyncError::Cancelled`].
pub(crate) fn cancel_downloads(app: &AppHandle) {
    let downloads = app.state::<PackDownloads>();
    let flags: Vec<Arc<AtomicBool>> = downloads
        .0
        .lock()
        .expect("pack downloads")
        .values()
        .cloned()
        .collect();
    for flag in &flags {
        flag.store(true, Ordering::SeqCst);
    }
    log::info!("language pack downloads: cancel requested for {} pack(s)", flags.len());
}

fn start_download(app: &AppHandle, language: Language) {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let downloads_state = app.state::<PackDownloads>();
        let mut downloads = downloads_state.0.lock().expect("pack downloads");
        if downloads.contains_key(language.pack()) {
            log::info!("language pack already downloading: pack={}", language.pack());
            return;
        }
        downloads.insert(language.pack(), Arc::clone(&cancel));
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

    // Remember the current choice: if the user picks another language while the pack is
    // downloading, the finished download must not override it.
    let baseline = SettingsStore::for_app()
        .map(|s| s.load().language)
        .unwrap_or(LanguageMode::DEFAULT);
    let worker_app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("sotto-pack-download".to_owned())
        .spawn(move || {
            let result = download_blocking(&worker_app, language, &cancel);
            let runner = worker_app.clone();
            let done_app = worker_app.clone();
            let _ = runner.run_on_main_thread(move || {
                finish_download(&done_app, language, baseline, result);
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

/// Downloads the pack of `language` (if needed) and then switches to it.
#[tauri::command]
pub(crate) fn download_language_pack(app: AppHandle, language: String) -> Result<(), String> {
    let mode = LanguageMode::parse(&language).map_err(|e| e.to_string())?;
    let LanguageMode::Fixed(lang) = mode else {
        return apply_language(&app, LanguageMode::Auto);
    };
    request_language(&app, lang)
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
    if let Some(flag) = downloads.0.lock().expect("pack downloads").get(lang.pack()) {
        flag.store(true, Ordering::SeqCst);
        log::info!("language pack download cancel requested: language={}", lang.code());
    }
    Ok(())
}
