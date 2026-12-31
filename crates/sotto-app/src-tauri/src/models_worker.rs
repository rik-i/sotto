use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use sotto_core::models::{self, ModelManifest, ModelSyncError, ModelSyncPhase, ModelSyncProgress};
use sotto_core::paths;
use sotto_core::recognition::Recognizer;
use tauri::{AppHandle, Emitter, Manager};

use crate::{launch, show_status, shell_report, ShellState, StatusState, STATUS_WINDOW};

static DICTATION_STARTED: AtomicBool = AtomicBool::new(false);

pub struct RecognizerSlot(pub Mutex<Option<Arc<Recognizer>>>);

pub struct ModelBootstrap {
    pub inflight: AtomicBool,
    pub force_redownload: AtomicBool,
}

impl ModelBootstrap {
    pub fn new() -> ModelBootstrap {
        ModelBootstrap {
            inflight: AtomicBool::new(false),
            force_redownload: AtomicBool::new(false),
        }
    }
}

pub fn spawn_model_bootstrap(app: &AppHandle) {
    start_model_sync(app.clone());
}

pub fn retry_model_sync(app: AppHandle) {
    app.state::<ModelBootstrap>()
        .force_redownload
        .store(true, Ordering::SeqCst);
    start_model_sync(app);
}

fn start_model_sync(app: AppHandle) {
    let bootstrap = app.state::<ModelBootstrap>();
    if bootstrap.inflight.swap(true, Ordering::SeqCst) {
        return;
    }

    std::thread::Builder::new()
        .name("sotto-model-sync".to_owned())
        .spawn(move || {
            let result = run_sync(&app);
            let runner = app.clone();
            let done_app = app.clone();
            let _ = runner.run_on_main_thread(move || {
                finish_sync(&done_app, result);
                done_app
                    .state::<ModelBootstrap>()
                    .inflight
                    .store(false, Ordering::SeqCst);
            });
        })
        .expect("spawn model sync thread");
}

fn run_sync(app: &AppHandle) -> Result<Recognizer, ModelSyncError> {
    let models_dir = paths::effective_models_dir().ok_or(ModelSyncError::Io {
        path: std::path::PathBuf::from("models"),
        source: std::io::Error::new(std::io::ErrorKind::NotFound, "no models directory"),
    })?;
    let manifest = ModelManifest::embedded();

    let needs_download = !models::models_match_manifest(&models_dir, &manifest).unwrap_or(false);
    if needs_download {
        let runner = app.clone();
        let ui_app = app.clone();
        let _ = runner.run_on_main_thread(move || {
            show_status(&ui_app);
            set_shell(&ui_app, |shell| {
                shell.status = StatusState::Downloading;
                shell.error = None;
                shell.show_retry = false;
                shell.partial.clear();
            });
        });
    }

    let force = app
        .state::<ModelBootstrap>()
        .force_redownload
        .swap(false, Ordering::SeqCst);
    models::ensure_models_with(&models_dir, &manifest, force, |progress| {
        let progress_app = app.clone();
        let runner = app.clone();
        let _ = runner.run_on_main_thread(move || {
            apply_progress(&progress_app, &progress);
        });
    })
}

fn finish_sync(app: &AppHandle, result: Result<Recognizer, ModelSyncError>) {
    match result {
        Ok(recognizer) => {
            let slot = app.state::<RecognizerSlot>();
            *slot.0.lock().expect("recognizer slot") = Some(Arc::new(recognizer));
            set_shell(app, |shell| {
                shell.status = StatusState::Idle;
                shell.error = None;
                shell.show_retry = false;
                shell.partial.clear();
            });
            if !DICTATION_STARTED.swap(true, Ordering::SeqCst) {
                crate::dictation::start(app);
            }
            run_cold_start_commands(app);
        }
        Err(err) => {
            log::error!("model sync failed: {err}");
            let ui = app
                .state::<Mutex<ShellState>>()
                .lock()
                .expect("shell")
                .ui_language;
            shell_report::enter_error(app, model_error_message(&err, ui), true);
            set_shell(app, |shell| {
                shell.show_retry = true;
                shell.partial.clear();
            });
        }
    }
    emit_refresh(app);
}

fn apply_progress(app: &AppHandle, progress: &ModelSyncProgress) {
    if matches!(progress.phase, ModelSyncPhase::Downloading) {
        show_status(app);
    }
    set_shell(app, |shell| {
        shell.error = None;
        shell.show_retry = false;
        shell.status = match progress.phase {
            ModelSyncPhase::Downloading => StatusState::Downloading,
            ModelSyncPhase::Verifying => StatusState::Verifying,
            ModelSyncPhase::Loading => StatusState::Loading,
        };
        shell.partial = match progress.phase {
            ModelSyncPhase::Downloading => format!(
                "{}  {} / {}",
                progress.file_name,
                format_bytes(progress.bytes_done),
                format_bytes(progress.bytes_total)
            ),
            ModelSyncPhase::Verifying => progress.file_name.clone(),
            ModelSyncPhase::Loading => String::new(),
        };
    });
    emit_refresh(app);
}

fn model_error_message(err: &ModelSyncError, ui: sotto_core::settings::UiLanguage) -> String {
    let key = match err {
        ModelSyncError::Download { .. } => "status.error.model_download",
        ModelSyncError::Verify { .. } => "status.error.model_verify",
        ModelSyncError::Load(_) => "status.error.model_load",
        ModelSyncError::Io { .. } | ModelSyncError::Manifest(_) => "status.error.model_io",
    };
    sotto_core::strings::text(ui, key).to_owned()
}

fn format_bytes(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1} MB", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1} KB", n as f64 / 1_000.0)
    } else {
        format!("{n} B")
    }
}

fn run_cold_start_commands(app: &AppHandle) {
    let flags = app.state::<launch::ColdStartFlags>();
    if flags.take_pending_toggle() {
        app.state::<crate::hotkey_hub::HotkeyHub>()
            .send(crate::hotkey_hub::HotkeyHubMsg::TrayToggle);
    } else if flags.take_pending_paste_last() {
        let _ = crate::paste_last::paste_last_transcript(app);
    }
}

fn set_shell(app: &AppHandle, update: impl FnOnce(&mut ShellState)) {
    let state = app.state::<Mutex<ShellState>>();
    let mut shell = state.lock().expect("shell state");
    let from = shell.status;
    update(&mut shell);
    shell_report::log_status_change(from, shell.status);
}

fn emit_refresh(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STATUS_WINDOW) {
        let _ = window.emit("status-refresh", ());
    }
}