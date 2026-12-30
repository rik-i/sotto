use sotto_core::settings::UiLanguage;
use sotto_core::strings::text;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

const PASTE_SKIPPED_MARKER: &str = "Paste skipped";

pub fn request_permission(app: &AppHandle) {
    let _ = app.notification().request_permission();
}

pub fn notify_error_if_status_hidden(app: &AppHandle, ui: UiLanguage, error: &str) {
    if error.contains(PASTE_SKIPPED_MARKER) {
        return;
    }
    let visible = crate::shell_report::status_window_visible(app);
    if visible {
        return;
    }
    let title = text(ui, "notification.error.title");
    let _ = app
        .notification()
        .builder()
        .title(title)
        .body(error)
        .show();
}