use tauri::{AppHandle, Manager};

use crate::{notify, refresh_all_windows, show_status, ShellState, StatusState, STATUS_WINDOW};

pub(crate) fn status_window_visible(app: &AppHandle) -> bool {
    app.get_webview_window(STATUS_WINDOW)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

pub(crate) fn ui_language(app: &AppHandle) -> sotto_core::settings::UiLanguage {
    app.state::<std::sync::Mutex<ShellState>>()
        .lock()
        .expect("shell")
        .ui_language
}

pub(crate) fn log_status_change(from: StatusState, to: StatusState) {
    if from != to {
        crate::logging::log_status_transition(Some(from), to);
    }
}

pub(crate) fn enter_error(app: &AppHandle, message: String, force_show_status: bool) {
    log::error!("{message}");
    let visible_before = status_window_visible(app);
    let ui = ui_language(app);
    {
        let shell_state = app.state::<std::sync::Mutex<ShellState>>();
        let mut shell = shell_state.lock().expect("shell");
        let from = shell.status;
        shell.status = StatusState::Error;
        shell.error = Some(message.clone());
        log_status_change(from, StatusState::Error);
    }
    if force_show_status || visible_before {
        show_status(app);
    } else {
        notify::notify_error_if_status_hidden(app, ui, &message);
    }
    refresh_all_windows(app);
    crate::tray_menu::sync_tray_from_app(app);
}