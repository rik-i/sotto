use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

use sotto_core::hotkey::RecordingMode;
use sotto_core::instance::{InstanceCommand, InstanceServer};
use sotto_core::language::LanguageMode;
use sotto_core::paths;
use sotto_core::settings::{Settings, SettingsStore, Theme, UiLanguage};
use sotto_core::strings::{self, text};

pub mod autostart;
pub mod launch;
mod logging;
mod models_worker;
mod language_packs;
mod notify;
mod settings_dictation_test;
mod settings_window;
mod shell_report;
mod hotkey_hub;
mod hotkey_main;
mod hotkeys;
mod shortcut_capture;
mod audio_devices;
mod overlay;
mod overlay_place;
mod clipboard_snap;
mod paste_last;
mod paste_messages;
mod paste_session;
mod paste_types;
mod platform;
mod tray_menu;
mod tray_state;
mod updates;
mod dictation;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;

pub(crate) const STATUS_WINDOW: &str = "status";
pub(crate) const SETTINGS_WINDOW: &str = "settings";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub(crate) enum StatusState {
    Idle,
    Recording,
    Transcribing,
    Pasting,
    Downloading,
    Verifying,
    Loading,
    Error,
}

impl StatusState {
    fn key(self) -> &'static str {
        match self {
            StatusState::Idle => "status.state.idle",
            StatusState::Recording => "status.state.recording",
            StatusState::Transcribing => "status.state.transcribing",
            StatusState::Pasting => "status.state.pasting",
            StatusState::Downloading => "status.state.downloading",
            StatusState::Verifying => "status.state.verifying",
            StatusState::Loading => "status.state.loading",
            StatusState::Error => "status.state.error",
        }
    }
}

pub(crate) struct ShellState {
    ui_language: UiLanguage,
    theme: Theme,
    recognition_language: LanguageMode,
    status: StatusState,
    recording_mode: Option<RecordingMode>,
    partial: String,
    error: Option<String>,
    notice: Option<String>,
    show_retry: bool,
    tray_available: bool,
    status_closable: bool,
}

pub(crate) struct DictationCancel(pub std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>);

impl ShellState {
    fn from_settings(settings: &Settings) -> ShellState {
        ShellState {
            ui_language: settings.ui_language,
            theme: settings.theme,
            recognition_language: settings.language,
            status: StatusState::Loading,
            recording_mode: None,
            partial: String::new(),
            error: None,
            notice: None,
            show_retry: false,
            tray_available: true,
            status_closable: true,
        }
    }
}

#[derive(Serialize)]
struct StatusView {
    catalog: std::collections::BTreeMap<String, String>,
    theme: &'static str,
    state: StatusState,
    state_key: &'static str,
    language_label: String,
    partial_display: String,
    error: Option<String>,
    notice: Option<String>,
    show_retry: bool,
    status_closable: bool,
    accessibility_granted: Option<bool>,
    microphone_granted: Option<bool>,
}

fn status_state_key(status: StatusState, recording_mode: Option<RecordingMode>) -> &'static str {
    match status {
        StatusState::Recording => match recording_mode {
            Some(RecordingMode::PushToTalk) => "status.state.recording.ptt",
            Some(RecordingMode::Toggle) => "status.state.recording.toggle",
            None => "status.state.recording",
        },
        _ => status.key(),
    }
}

pub(crate) fn language_label(lang: UiLanguage, mode: LanguageMode) -> String {
    let key = match mode {
        LanguageMode::Auto => "language.auto",
        LanguageMode::Fixed(l) => l.label_key(),
    };
    text(lang, key).to_owned()
}

fn build_status_view(state: &ShellState) -> StatusView {
    let lang = state.ui_language;
    let partial_display = if state.partial.trim().is_empty() {
        text(lang, "status.partial.empty").to_owned()
    } else {
        state.partial.clone()
    };
    StatusView {
        catalog: strings::catalog(lang),
        theme: state.theme.code(),
        state: state.status,
        state_key: status_state_key(state.status, state.recording_mode),
        language_label: language_label(lang, state.recognition_language),
        partial_display,
        error: state.error.clone(),
        notice: state.notice.clone(),
        show_retry: state.show_retry,
        status_closable: state.status_closable,
        #[cfg(target_os = "macos")]
        accessibility_granted: Some(crate::macos::accessibility::is_trusted(false)),
        #[cfg(not(target_os = "macos"))]
        accessibility_granted: None,
        #[cfg(target_os = "macos")]
        microphone_granted: crate::macos::microphone::is_granted(),
        #[cfg(not(target_os = "macos"))]
        microphone_granted: None,
    }
}

/// Keeps the native window titles in the same language as the interface.
/// Applies the in-app theme to the native windows so native controls (select popups,
/// scrollbars) match it: AppKit's popup menus follow NSApp appearance, not CSS.
pub(crate) fn apply_window_theme(app: &AppHandle, theme: Theme) {
    let native = match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    };
    for label in [STATUS_WINDOW, SETTINGS_WINDOW, overlay::OVERLAY_WINDOW] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.set_theme(native);
        }
    }
}

pub(crate) fn apply_window_titles(app: &AppHandle, ui: UiLanguage) {
    if let Some(window) = app.get_webview_window(STATUS_WINDOW) {
        let _ = window.set_title(text(ui, "status.title"));
    }
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        let _ = window.set_title(text(ui, "settings.title"));
    }
}

pub(crate) fn refresh_all_windows(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(STATUS_WINDOW) {
        let _ = window.emit("status-refresh", ());
    }
    if let Some(window) = app.get_webview_window(SETTINGS_WINDOW) {
        if window.is_visible().unwrap_or(false) {
            let _ = window.emit("settings-refresh", ());
        }
    }
}

fn ensure_app_dirs() {
    let Some(data) = paths::app_data_dir() else {
        return;
    };
    let _ = std::fs::create_dir_all(&data);
    if let Some(logs) = paths::logs_dir() {
        let _ = std::fs::create_dir_all(&logs);
    }
}

fn repair_settings_on_disk() {
    if let Some(store) = sotto_core::settings::SettingsStore::for_app() {
        let _ = store.load_migrated();
    }
}

fn is_first_launch() -> bool {
    paths::first_launch_marker_path().is_none_or(|p| !p.exists())
}

fn mark_first_launch_done() {
    if let Some(marker) = paths::first_launch_marker_path() {
        if let Some(parent) = marker.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(marker, b"1");
    }
}

fn show_status_without_focus(window: &WebviewWindow) {
    let _ = window.set_focusable(false);
    let _ = window.show();
    let _ = window.emit("status-refresh", ());
}

pub(crate) fn settings_window_focused(app: &AppHandle) -> bool {
    app.get_webview_window(SETTINGS_WINDOW)
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false)
}

pub(crate) fn show_status(app: &AppHandle) {
    let Some(window) = app.get_webview_window(STATUS_WINDOW) else {
        return;
    };
    let ui = app
        .state::<Mutex<ShellState>>()
        .lock()
        .map(|shell| shell.ui_language)
        .unwrap_or(sotto_core::settings::UiLanguage::DEFAULT);
    apply_window_titles(app, ui);
    show_status_without_focus(&window);
}

pub(crate) fn rebuild_tray(app: &AppHandle, ui_language: UiLanguage) -> tauri::Result<()> {
    let _ = ui_language;
    if app.tray_by_id("main").is_some() {
        tray_menu::sync_tray_from_app(app);
        return Ok(());
    }

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-idle.png"))?;
    let ui = {
        let shell = app.state::<Mutex<ShellState>>();
        shell.lock().expect("shell").ui_language
    };

    let menu = tray_menu::build_menu(app)?;
    let mut builder = TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip(text(ui, "app.name"))
        .menu(&menu)
        .on_menu_event(|app, event| {
            tray_menu::handle_tray_event(app, event.id().as_ref());
        });

    #[cfg(target_os = "macos")]
    {
        use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
        builder = builder
            .show_menu_on_left_click(false)
            .show_menu_on_right_click(false)
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left | MouseButton::Right,
                    button_state: MouseButtonState::Down,
                    ..
                } = event
                {
                    tray_menu::schedule_show_menu(tray.app_handle());
                }
            });
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.show_menu_on_left_click(true);
    }

    builder.build(app)?;
    tray_menu::sync_tray_from_app(app);
    #[cfg(target_os = "macos")]
    tray_menu::warmup_status_item_menu();
    Ok(())
}

pub(crate) fn request_quit(app: &AppHandle) {
    let quitting = app.state::<Quitting>();
    quitting.0.store(true, Ordering::SeqCst);
    crate::paste_session::restore_if_needed();
    if let Some(tx) = app
        .state::<DictationCancel>()
        .0
        .lock()
        .ok()
        .and_then(|g| g.clone())
    {
        let _ = tx.send(());
    }
    app.state::<crate::hotkey_hub::HotkeyHub>()
        .send(crate::hotkey_hub::HotkeyHubMsg::Quit);
    *app.state::<tray_state::LastTranscript>()
        .0
        .lock()
        .expect("last") = None;
    let _ = crate::hotkey_main::run_on_main(app, crate::hotkey_main::pause);
    app.exit(0);
}

#[tauri::command]
fn get_status_view(shell: State<'_, Mutex<ShellState>>) -> StatusView {
    build_status_view(&shell.lock().expect("shell state lock"))
}

/// Version from the workspace `Cargo.toml`; release tags share the same value.
#[tauri::command]
fn app_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[tauri::command]
fn open_settings(app: AppHandle) {
    settings_window::open_settings(&app);
}

#[tauri::command]
fn cancel_recording_from_settings(app: AppHandle) {
    settings_dictation_test::cancel_settings_dictation_test(&app);
    let signals = app.state::<DictationCancel>();
    if let Some(tx) = signals.0.lock().expect("cancel").clone() {
        let _ = tx.send(());
    }
}

/// Preview hook: the settings window calls this when the theme select changes, so
/// native popups switch appearance before the change is saved.
#[tauri::command]
fn apply_theme(app: AppHandle, theme: String) {
    apply_window_theme(&app, Theme::parse(&theme).unwrap_or(Theme::DEFAULT));
}

#[tauri::command]
fn open_project_page(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url("https://github.com/rik-i/sotto", None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    request_quit(&app);
}

#[tauri::command]
fn retry_models(app: AppHandle) {
    models_worker::retry_model_sync(app);
}

#[cfg(target_os = "macos")]
#[tauri::command]
fn open_accessibility_settings(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
            None::<&str>,
        )
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
#[tauri::command]
fn open_microphone_settings(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
            None::<&str>,
        )
        .map_err(|e| e.to_string())
}

fn dispatch_instance_command(app: &AppHandle, command: InstanceCommand) {
    match command {
        InstanceCommand::ShowStatus => show_status(app),
        InstanceCommand::Toggle => {
            app.state::<crate::hotkey_hub::HotkeyHub>()
                .send(crate::hotkey_hub::HotkeyHubMsg::TrayToggle);
        }
        InstanceCommand::Cancel => {
            app.state::<crate::hotkey_hub::HotkeyHub>()
                .send(crate::hotkey_hub::HotkeyHubMsg::TrayCancel);
        }
        InstanceCommand::PasteLast => {
            let _ = crate::paste_last::paste_last_transcript(app);
        }
    }
}

pub(crate) struct Quitting(pub AtomicBool);

pub fn run(instance: InstanceServer, options: launch::LaunchOptions) {
    ensure_app_dirs();
    repair_settings_on_disk();

    let settings = SettingsStore::for_app()
        .map(|store| store.load_migrated())
        .unwrap_or_default();
    let first_launch = is_first_launch();
    let shell = ShellState::from_settings(&settings);
    let cold_flags = launch::ColdStartFlags::from_options(&options);

    let instance = Arc::new(Mutex::new(instance));

    let mut builder = tauri::Builder::default()
        .enable_macos_default_menu(false)
        .plugin(logging::file_plugin_builder().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build());
    builder = autostart::install_autostart_plugin(builder);

    let builder = builder
        .manage(Mutex::new(shell))
        .manage(models_worker::RecognizerSlot(Mutex::new(None)))
        .manage(models_worker::ModelBootstrap::new())
        .manage(language_packs::PackDownloads::new())
        .manage(Arc::clone(&instance))
        .manage(Quitting(AtomicBool::new(false)))
        .manage(DictationCancel(std::sync::Mutex::new(None)))
        .manage(crate::hotkey_hub::HotkeyHub::new())
        .manage(crate::shortcut_capture::ShortcutCapture(std::sync::Mutex::new(None)))
        .manage(tray_state::LastTranscript(std::sync::Mutex::new(None)))
        .manage(cold_flags);

    let builder = builder
        .manage(crate::audio_devices::LevelMeterSlot(std::sync::Mutex::new(None)))
        .manage(settings_dictation_test::SettingsDictationTest::new());

    builder
        .invoke_handler(tauri::generate_handler![
            get_status_view,
            app_version,
            open_settings,
            settings_window::get_settings_editor,
            settings_window::get_strings_catalog,
            settings_window::save_settings,
            settings_window::reset_settings,
            cancel_recording_from_settings,
            shortcut_capture::begin_shortcut_capture,
            shortcut_capture::cancel_shortcut_capture,
            shortcut_capture::finish_shortcut_capture,
            shortcut_capture::get_capture_status,
            settings_window::start_input_level_meter,
            settings_window::stop_input_level_meter,
            settings_dictation_test::settings_dictation_test_active,
            settings_dictation_test::begin_settings_dictation_test,
            settings_dictation_test::finish_settings_dictation_test,
            retry_models,
            language_packs::download_language_pack,
            language_packs::cancel_language_pack_download,
            language_packs::delete_language_pack,
            quit_app,
            logging::open_logs_folder,
            open_project_page,
            updates::check_update,
            updates::install_update,
            updates::open_update_download_page,
            apply_theme,
            #[cfg(target_os = "macos")]
            open_accessibility_settings,
            #[cfg(target_os = "macos")]
            open_microphone_settings
        ])
        .setup(move |app| {
            crate::logging::log_startup_banner();
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            apply_window_titles(app.handle(), settings.ui_language);
            apply_window_theme(app.handle(), settings.theme);
            let tray_result = rebuild_tray(app.handle(), settings.ui_language);
            let tray_available = tray_result.is_ok();
            if let Err(err) = tray_result {
                log::warn!("system tray unavailable: {err}");
            }

            {
                let shell_state = app.state::<Mutex<ShellState>>();
                let mut shell = shell_state.lock().expect("shell");
                shell.tray_available = tray_available;
                shell.status_closable = tray_available;
            }

            if let Some(window) = app.get_webview_window(STATUS_WINDOW) {
                let _ = window.set_focusable(false);
            }

            if platform::overlay_supported()
                && let Some(window) = app.get_webview_window(overlay::OVERLAY_WINDOW)
            {
                let _ = window.set_ignore_cursor_events(true);
                let _ = window.set_always_on_top(true);
                let _ = window.set_focusable(false);
                let _ = window.set_visible_on_all_workspaces(true);
            }

            let _ = hotkey_main::init();
            autostart::sync_autostart_from_settings(app.handle());

            if first_launch {
                notify::request_permission(app.handle());
                #[cfg(target_os = "macos")]
                {
                    let _ = crate::macos::accessibility::is_trusted(true);
                    let show_on_start = !options.autostart && !tray_available;
                    if show_on_start {
                        show_status(app.handle());
                    }
                }
                mark_first_launch_done();
            }

            let click_app = app.handle().clone();
            let _ = app.handle().notification().on_action(move |_action| {
                show_status(&click_app);
            });

            let app_handle = app.handle().clone();
            let server = Arc::clone(&instance);
            std::thread::Builder::new()
                .name("sotto-instance-dispatch".to_owned())
                .spawn(move || {
                    loop {
                        let command = {
                            let guard = server.lock().expect("instance lock");
                            guard.commands().recv_timeout(Duration::from_millis(400))
                        };
                        let Ok(command) = command else { continue };
                        let runner = app_handle.clone();
                        let target = app_handle.clone();
                        let _ = runner.run_on_main_thread(move || {
                            dispatch_instance_command(&target, command);
                        });
                    }
                })
                .expect("spawn instance dispatcher");

            models_worker::spawn_model_bootstrap(app.handle());

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(true) = event {
                match window.label() {
                    STATUS_WINDOW => {
                        let _ = window.emit("status-refresh", ());
                    }
                    SETTINGS_WINDOW => {
                        let app = window.app_handle();
                        let _ = window.emit("settings-refresh", ());
                        let _ = settings_window::try_start_level_meter(app, None);
                    }
                    _ => {}
                }
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                match window.label() {
                    STATUS_WINDOW => {
                        api.prevent_close();
                        let closable = window
                            .app_handle()
                            .state::<Mutex<ShellState>>()
                            .lock()
                            .map(|s| s.status_closable)
                            .unwrap_or(true);
                        if closable {
                            let _ = window.hide();
                        }
                    }
                    SETTINGS_WINDOW => {
                        // Keep the window alive so it can be reopened from the tray or
                        // the status window; closing just hides it.
                        api.prevent_close();
                        let app = window.app_handle();
                        settings_dictation_test::cancel_settings_dictation_test(app);
                        if let Some(tx) = app
                            .state::<DictationCancel>()
                            .0
                            .lock()
                            .ok()
                            .and_then(|g| g.clone())
                        {
                            let _ = tx.send(());
                        }
                        audio_devices::stop_level_meter(app);
                        let _ = window.hide();
                    }
                    _ => {}
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::ExitRequested { api, code, .. } = event {
                let quitting = app.state::<Quitting>();
                if !quitting.0.load(Ordering::SeqCst) && code.is_none() {
                    api.prevent_exit();
                }
            }
        });
}