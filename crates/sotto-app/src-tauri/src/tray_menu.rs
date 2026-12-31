use std::sync::Mutex;
use std::time::Duration;

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Wry};

use sotto_core::language::{Language, LanguageMode};
use sotto_core::settings::{SettingsStore, UiLanguage};
use sotto_core::strings::text;

use crate::tray_state::LastTranscript;
use crate::{language_label, show_status, ShellState, StatusState};

#[derive(Clone, Copy, PartialEq, Eq)]
struct TraySnapshot {
    status: StatusState,
    ui: UiLanguage,
    language: LanguageMode,
    recording: bool,
    has_last: bool,
    overlay: bool,
    sound: bool,
    autostart: bool,
}

static LAST_TRAY: Mutex<Option<TraySnapshot>> = Mutex::new(None);

pub fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let shell = app.state::<std::sync::Mutex<ShellState>>();
    let shell = shell.lock().expect("shell");
    let last = app.state::<LastTranscript>();
    build_menu_for(app, &shell, last.inner())
}

fn build_menu_for(
    app: &AppHandle,
    shell: &ShellState,
    last: &LastTranscript,
) -> tauri::Result<Menu<Wry>> {
    let ui = shell.ui_language;
    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    let recording = shell.status == StatusState::Recording;
    let has_last = last.0.lock().expect("last").is_some();

    let status_line = MenuItem::with_id(
        app,
        "status_line",
        format!("\u{25cf} {}", text(ui, shell.status.key())),
        true,
        None::<&str>,
    )?;

    let toggle = MenuItem::with_id(
        app,
        "toggle",
        text(ui, if recording { "tray.stop" } else { "tray.start" }),
        true,
        None::<&str>,
    )?;
    let paste_last = MenuItem::with_id(
        app,
        "paste_last",
        text(ui, "tray.paste_last"),
        has_last,
        None::<&str>,
    )?;

    let lang_ru = CheckMenuItem::with_id(
        app,
        "lang_ru",
        language_label(ui, LanguageMode::Fixed(Language::Ru)),
        true,
        settings.language == LanguageMode::Fixed(Language::Ru),
        None::<&str>,
    )?;
    let lang_en = CheckMenuItem::with_id(
        app,
        "lang_en",
        language_label(ui, LanguageMode::Fixed(Language::En)),
        true,
        settings.language == LanguageMode::Fixed(Language::En),
        None::<&str>,
    )?;
    let lang_uk = CheckMenuItem::with_id(
        app,
        "lang_uk",
        language_label(ui, LanguageMode::Fixed(Language::Uk)),
        true,
        settings.language == LanguageMode::Fixed(Language::Uk),
        None::<&str>,
    )?;
    let lang_auto = CheckMenuItem::with_id(
        app,
        "lang_auto",
        language_label(ui, LanguageMode::Auto),
        true,
        settings.language == LanguageMode::Auto,
        None::<&str>,
    )?;
    let language = Submenu::with_id_and_items(
        app,
        "language",
        text(ui, "tray.language"),
        true,
        &[&lang_ru, &lang_en, &lang_uk, &lang_auto],
    )?;

    let quick_overlay = CheckMenuItem::with_id(
        app,
        "quick_overlay",
        text(ui, "tray.quick.overlay"),
        true,
        settings.overlay_enabled,
        None::<&str>,
    )?;
    let quick_sound = CheckMenuItem::with_id(
        app,
        "quick_sound",
        text(ui, "tray.quick.sound"),
        true,
        settings.sound_feedback,
        None::<&str>,
    )?;
    let quick_autostart = CheckMenuItem::with_id(
        app,
        "quick_autostart",
        text(ui, "tray.quick.autostart"),
        true,
        settings.autostart,
        None::<&str>,
    )?;
    let ui_lang_en = CheckMenuItem::with_id(
        app,
        "ui_lang_en",
        text(ui, "ui_language.en"),
        true,
        settings.ui_language == UiLanguage::En,
        None::<&str>,
    )?;
    let ui_lang_ru = CheckMenuItem::with_id(
        app,
        "ui_lang_ru",
        text(ui, "ui_language.ru"),
        true,
        settings.ui_language == UiLanguage::Ru,
        None::<&str>,
    )?;
    let ui_language = Submenu::with_id_and_items(
        app,
        "ui_language",
        text(ui, "tray.quick.ui_language"),
        true,
        &[&ui_lang_en, &ui_lang_ru],
    )?;
    let open_settings = MenuItem::with_id(
        app,
        "open_settings",
        text(ui, "tray.open_settings"),
        true,
        None::<&str>,
    )?;
    let open_logs = MenuItem::with_id(
        app,
        "open_logs",
        text(ui, "tray.open_logs"),
        true,
        None::<&str>,
    )?;
    let quick_sep = PredefinedMenuItem::separator(app)?;
    let settings_menu = Submenu::with_id_and_items(
        app,
        "settings",
        text(ui, "tray.settings"),
        true,
        &[
            &quick_overlay,
            &quick_sound,
            &quick_autostart,
            &quick_sep,
            &ui_language,
            &open_settings,
            &open_logs,
        ],
    )?;

    let quit = MenuItem::with_id(app, "quit", text(ui, "tray.quit"), true, None::<&str>)?;

    let sep_a = PredefinedMenuItem::separator(app)?;
    let sep_b = PredefinedMenuItem::separator(app)?;
    let sep_c = PredefinedMenuItem::separator(app)?;

    if recording {
        let cancel = MenuItem::with_id(
            app,
            "cancel_recording",
            text(ui, "tray.cancel"),
            true,
            None::<&str>,
        )?;
        Menu::with_items(
            app,
            &[
                &status_line, &sep_a, &toggle, &cancel, &paste_last, &sep_b, &language,
                &settings_menu, &sep_c, &quit,
            ],
        )
    } else {
        Menu::with_items(
            app,
            &[
                &status_line, &sep_a, &toggle, &paste_last, &sep_b, &language, &settings_menu,
                &sep_c, &quit,
            ],
        )
    }
}

pub fn sync_tray_from_app(app: &AppHandle) {
    let handle = app.clone();
    if let Err(err) = app.run_on_main_thread(move || {
        sync_tray_now(&handle);
    }) {
        log::warn!("tray sync dispatch: {err}");
    }
}

fn sync_tray_now(app: &AppHandle) {
    let shell = app.state::<std::sync::Mutex<ShellState>>();
    let shell = shell.lock().expect("shell");
    let last = app.state::<LastTranscript>();
    if let Err(err) = sync_tray(app, &shell, last.inner()) {
        log::warn!("tray sync: {err}");
    }
}

pub fn sync_tray(app: &AppHandle, shell: &ShellState, last: &LastTranscript) -> tauri::Result<()> {
    let ui = shell.ui_language;
    let settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    let recording = shell.status == StatusState::Recording;
    let has_last = last.0.lock().expect("last").is_some();
    let snap = TraySnapshot {
        status: shell.status,
        ui,
        language: settings.language,
        recording,
        has_last,
        overlay: settings.overlay_enabled,
        sound: settings.sound_feedback,
        autostart: settings.autostart,
    };
    let menu_changed = {
        let mut last_snap = LAST_TRAY.lock().expect("tray snap");
        let changed = last_snap.as_ref() != Some(&snap);
        *last_snap = Some(snap);
        changed
    };

    if let Some(tray) = app.tray_by_id("main") {
        if menu_changed {
            let menu = build_menu_for(app, shell, last)?;
            tray.set_menu(Some(menu))?;
        }
        let tooltip = match shell.status {
            StatusState::Recording => format!("{} — {}", text(ui, "app.name"), text(ui, "status.state.recording")),
            StatusState::Error => format!("{} — {}", text(ui, "app.name"), text(ui, "status.state.error")),
            _ => text(ui, "app.name").to_owned(),
        };
        tray.set_tooltip(Some(tooltip))?;
        let (bytes, template) = match shell.status {
            StatusState::Recording => (include_bytes!("../icons/tray-recording.png").as_slice(), false),
            StatusState::Error => (include_bytes!("../icons/tray-error.png").as_slice(), false),
            _ => (include_bytes!("../icons/tray-idle.png").as_slice(), true),
        };
        if let Ok(icon) = tauri::image::Image::from_bytes(bytes) {
            if template {
                let _ = tray.set_icon_templated(Some(icon));
            } else {
                let _ = tray.set_icon(Some(icon));
            }
        }
    }
    Ok(())
}

pub fn handle_tray_event(app: &AppHandle, id: &str) {
    match id {
        "status_line" | "show_status" => show_status(app),
        "toggle" => {
            app.state::<crate::hotkey_hub::HotkeyHub>()
                .send(crate::hotkey_hub::HotkeyHubMsg::TrayToggle);
        }
        "cancel_recording" => {
            app.state::<crate::hotkey_hub::HotkeyHub>()
                .send(crate::hotkey_hub::HotkeyHubMsg::TrayCancel);
        }
        "paste_last" => {
            if let Err(err) = crate::paste_last::paste_last_transcript(app) {
                log::debug!("paste last: {err}");
            }
        }
        "lang_ru" | "lang_en" | "lang_uk" | "lang_auto" => {
            if let Err(err) = set_language_from_tray(app, id) {
                log::warn!("tray language: {err}");
            }
        }
        "quick_overlay" | "quick_sound" | "quick_autostart" => {
            if let Err(err) = toggle_quick_setting(app, id) {
                log::warn!("tray setting: {err}");
            }
        }
        "ui_lang_en" | "ui_lang_ru" => {
            if let Err(err) = set_ui_language_from_tray(app, id) {
                log::warn!("tray ui language: {err}");
            }
        }
        "open_settings" | "settings" => crate::settings_window::open_settings(app),
        "open_logs" => {
            if let Err(err) = crate::logging::open_logs_folder(app.clone()) {
                log::warn!("open logs folder: {err}");
            }
        }
        "quit" => crate::request_quit(app),
        _ => {}
    }
}

fn toggle_quick_setting(app: &AppHandle, id: &str) -> Result<(), String> {
    let mut settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    match id {
        "quick_overlay" => settings.overlay_enabled = !settings.overlay_enabled,
        "quick_sound" => settings.sound_feedback = !settings.sound_feedback,
        "quick_autostart" => settings.autostart = !settings.autostart,
        _ => return Ok(()),
    }
    let store = SettingsStore::for_app().ok_or_else(|| "no settings path".to_owned())?;
    store.save(&settings).map_err(|e| e.to_string())?;
    if id == "quick_autostart"
        && let Err(err) = crate::autostart::sync_autostart(app, settings.autostart)
    {
        log::warn!("autostart: {err}");
    }
    sync_tray_from_app(app);
    crate::refresh_all_windows(app);
    Ok(())
}

fn set_ui_language_from_tray(app: &AppHandle, id: &str) -> Result<(), String> {
    let ui = match id {
        "ui_lang_en" => UiLanguage::En,
        "ui_lang_ru" => UiLanguage::Ru,
        _ => return Ok(()),
    };
    let mut settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    settings.ui_language = ui;
    let store = SettingsStore::for_app().ok_or_else(|| "no settings path".to_owned())?;
    store.save(&settings).map_err(|e| e.to_string())?;
    {
        let shell = app.state::<std::sync::Mutex<ShellState>>();
        shell.lock().expect("shell").ui_language = ui;
    }
    crate::apply_window_titles(app, ui);
    sync_tray_from_app(app);
    crate::refresh_all_windows(app);
    Ok(())
}

fn set_language_from_tray(app: &AppHandle, id: &str) -> Result<(), String> {
    let mode = match id {
        "lang_ru" => LanguageMode::Fixed(Language::Ru),
        "lang_en" => LanguageMode::Fixed(Language::En),
        "lang_uk" => LanguageMode::Fixed(Language::Uk),
        "lang_auto" => LanguageMode::Auto,
        _ => return Ok(()),
    };
    let mut settings = SettingsStore::for_app()
        .map(|s| s.load())
        .unwrap_or_default();
    settings.language = mode;
    let store = SettingsStore::for_app().ok_or_else(|| "no settings path".to_owned())?;
    store.save(&settings).map_err(|e| e.to_string())?;
    {
        let shell = app.state::<std::sync::Mutex<ShellState>>();
        shell.lock().expect("shell").recognition_language = mode;
    }
    sync_tray_from_app(app);
    crate::refresh_all_windows(app);
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn schedule_show_menu(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(15));
        let popup = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if let Some(tray) = popup.tray_by_id("main")
                && let Err(err) = tray.show_menu()
            {
                log::warn!("tray menu: {err}");
            }
        });
    });
}

#[cfg(target_os = "macos")]
pub fn warmup_status_item_menu() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    NSApplication::sharedApplication(mtm).activate();
}