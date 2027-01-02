use std::sync::Mutex;

use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Wry};

use sotto_core::language::{Language, LanguageMode};
use sotto_core::settings::{SettingsStore, UiLanguage};
use sotto_core::shortcut::{Key, Shortcut};
use sotto_core::strings::text;

use crate::tray_state::LastTranscript;
use crate::{language_label, show_status, ShellState, StatusState};

#[derive(Clone, PartialEq, Eq)]
struct TraySnapshot {
    status: StatusState,
    ui: UiLanguage,
    language: LanguageMode,
    recording: bool,
    has_last: bool,
    overlay: bool,
    sound: bool,
    autostart: bool,
    recent: Vec<String>,
    installed: Vec<&'static str>,
    downloading: Vec<&'static str>,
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

    let toggle_accelerator = accelerator_for(&settings.toggle_shortcut);
    let toggle = MenuItem::with_id(
        app,
        "toggle",
        text(ui, if recording { "tray.stop" } else { "tray.start" }),
        true,
        toggle_accelerator.as_deref(),
    )?;
    let paste_last = MenuItem::with_id(
        app,
        "paste_last",
        text(ui, "tray.paste_last"),
        has_last,
        None::<&str>,
    )?;
    let cancel_download = if crate::language_packs::downloading_packs(app).is_empty() {
        None
    } else {
        Some(MenuItem::with_id(
            app,
            CANCEL_DOWNLOAD_ID,
            text(ui, "language.download_cancel"),
            true,
            None::<&str>,
        )?)
    };

    let installed = crate::language_packs::installed_pack_names();
    let is_installed = |language: Language| installed.contains(&language.pack());
    let language_menu = build_language_menu(app, &settings, ui, is_installed)?;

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
    let settings_sep = PredefinedMenuItem::separator(app)?;
    let settings_menu = Submenu::with_id_and_items(
        app,
        "settings",
        text(ui, "tray.settings"),
        true,
        &[
            &open_settings,
            &settings_sep,
            &quick_overlay,
            &quick_sound,
            &quick_autostart,
            &quick_sep,
            &ui_language,
            &open_logs,
        ],
    )?;

    // Standard quit equivalent: Cmd+Q on macOS, Ctrl+Q elsewhere.
    let quit = MenuItem::with_id(
        app,
        "quit",
        text(ui, "tray.quit"),
        true,
        Some("CmdOrCtrl+Q"),
    )?;

    let sep_a = PredefinedMenuItem::separator(app)?;
    let sep_b = PredefinedMenuItem::separator(app)?;
    let sep_c = PredefinedMenuItem::separator(app)?;

    let mut items: Vec<&dyn IsMenuItem<Wry>> = vec![&status_line, &sep_a, &toggle];
    if recording {
        let cancel = MenuItem::with_id(
            app,
            "cancel_recording",
            text(ui, "tray.cancel"),
            true,
            None::<&str>,
        )?;
        items.push(Box::leak(Box::new(cancel)));
    }
    if let Some(item) = &cancel_download {
        items.push(item);
    }
    items.push(&paste_last);
    items.push(&sep_b);
    items.push(&language_menu);
    items.push(&settings_menu);
    items.push(&sep_c);
    items.push(&quit);
    Menu::with_items(app, &items)
}

/// The `Language` submenu: automatic detection, then the recent languages and every
/// catalog language (alphabetical by the interface-language name).
fn build_language_menu(
    app: &AppHandle,
    settings: &sotto_core::settings::Settings,
    ui: UiLanguage,
    is_installed: impl Fn(Language) -> bool,
) -> tauri::Result<Submenu<Wry>> {
    let auto = CheckMenuItem::with_id(
        app,
        AUTO_ID,
        language_label(ui, LanguageMode::Auto),
        true,
        settings.language == LanguageMode::Auto,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;

    let recent_languages = settings.recent_language_list();
    let recent_items: Vec<CheckMenuItem<Wry>> = recent_languages
        .iter()
        .map(|language| language_item(app, *language, settings.language, ui))
        .collect::<tauri::Result<_>>()?;
    let recent_menu = group_menu(
        app,
        "lang_recent",
        text(ui, "language.recent"),
        text(ui, "language.recent_empty"),
        "lang_recent_empty",
        recent_items,
    )?;

    let mut installed_languages: Vec<Language> = Language::ALL
        .iter()
        .copied()
        .filter(|language| is_installed(*language))
        .collect();
    let mut other_languages: Vec<Language> = Language::ALL
        .iter()
        .copied()
        .filter(|language| !is_installed(*language))
        .collect();
    sort_by_label(&mut installed_languages, ui);
    sort_by_label(&mut other_languages, ui);
    let installed_items: Vec<CheckMenuItem<Wry>> = installed_languages
        .iter()
        .map(|language| language_item(app, *language, settings.language, ui))
        .collect::<tauri::Result<_>>()?;
    let installed_menu = group_menu(
        app,
        "lang_installed",
        text(ui, "language.installed"),
        text(ui, "language.installed"),
        "lang_installed_empty",
        installed_items,
    )?;
    let other_items: Vec<CheckMenuItem<Wry>> = other_languages
        .iter()
        .map(|language| language_item(app, *language, settings.language, ui))
        .collect::<tauri::Result<_>>()?;
    let other_menu = group_menu(
        app,
        "lang_other",
        text(ui, "language.other"),
        text(ui, "language.other_empty"),
        "lang_other_empty",
        other_items,
    )?;

    Submenu::with_id_and_items(
        app,
        "language",
        text(ui, "tray.language"),
        true,
        &[&auto, &sep, &recent_menu, &installed_menu, &other_menu],
    )
}

fn sort_by_label(languages: &mut [Language], ui: UiLanguage) {
    languages.sort_by_key(|language| text(ui, language.label_key()).to_lowercase());
}

/// A submenu whose items are `items`; when there are none, a single disabled placeholder
/// with `empty_label` is shown instead.
fn group_menu(
    app: &AppHandle,
    id: &str,
    title: &str,
    empty_label: &str,
    empty_id: &str,
    items: Vec<CheckMenuItem<Wry>>,
) -> tauri::Result<Submenu<Wry>> {
    let placeholder = if items.is_empty() {
        Some(MenuItem::with_id(app, empty_id, empty_label, false, None::<&str>)?)
    } else {
        None
    };
    let mut refs: Vec<&dyn IsMenuItem<Wry>> = Vec::new();
    match &placeholder {
        Some(item) => refs.push(item),
        None => refs.extend(items.iter().map(|i| i as &dyn IsMenuItem<Wry>)),
    }
    Submenu::with_id_and_items(app, id, title, true, &refs)
}

const AUTO_ID: &str = "lang_auto";
const FIXED_ID_PREFIX: &str = "lang:";
const CANCEL_DOWNLOAD_ID: &str = "cancel_download";

fn language_item(
    app: &AppHandle,
    language: Language,
    current: LanguageMode,
    ui: UiLanguage,
) -> tauri::Result<CheckMenuItem<Wry>> {
    CheckMenuItem::with_id(
        app,
        format!("{FIXED_ID_PREFIX}{}", language.code()),
        text(ui, language.label_key()),
        true,
        current == LanguageMode::Fixed(language),
        None::<&str>,
    )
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
        recent: settings.recent_languages.clone(),
        installed: crate::language_packs::installed_pack_names(),
        downloading: crate::language_packs::downloading_packs(app),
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
        let bytes = match shell.status {
            StatusState::Recording | StatusState::Transcribing | StatusState::Pasting => {
                include_bytes!("../icons/tray-recording.png").as_slice()
            }
            StatusState::Error => include_bytes!("../icons/tray-error.png").as_slice(),
            _ => include_bytes!("../icons/tray-idle.png").as_slice(),
        };
        if let Ok(icon) = tauri::image::Image::from_bytes(bytes) {
            let _ = tray.set_icon(Some(icon));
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
        AUTO_ID => {
            if let Err(err) = crate::language_packs::apply_language(app, LanguageMode::Auto) {
                log::warn!("tray language: {err}");
            }
        }
        _ if id.starts_with(FIXED_ID_PREFIX) => {
            let code = &id[FIXED_ID_PREFIX.len()..];
            let Some(language) = Language::from_code(code) else {
                log::warn!("tray language: unknown language {code}");
                return;
            };
            if let Err(err) = crate::language_packs::request_language(app, language) {
                log::warn!("tray language: {err}");
            }
        }
        CANCEL_DOWNLOAD_ID => crate::language_packs::cancel_downloads(app),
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

/// Renders a shortcut as a menu key equivalent (`Ctrl+Shift+Space`).
///
/// Returns `None` when the shortcut has no menu representation: a bare modifier, a
/// right-hand-only modifier (menus cannot distinguish sides), or no modifiers at all.
fn accelerator_for(shortcut: &Shortcut) -> Option<String> {
    let Shortcut::Combo { modifiers, key } = shortcut else {
        return None;
    };
    if modifiers.is_empty() || modifiers.iter().any(|press| press.right) {
        return None;
    }
    let mut parts: Vec<String> = modifiers
        .iter()
        .map(|press| press.modifier.canonical_name().to_owned())
        .collect();
    parts.push(match key {
        Key::Letter(c) => c.to_string(),
        Key::Digit(d) => d.to_string(),
        Key::F(n) => format!("F{n}"),
        other => other.canonical_name(),
    });
    Some(parts.join("+"))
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

/// Makes the accessory app the active application.
///
/// On a status-item click AppKit activates an accessory app and shows the menu in the same
/// event cycle; if the app was not active before, the open menu (or its submenu) gets
/// dismissed. Warming activation up front — with `ignoreOtherApps: true`, since the
/// cooperative `activate()` does not activate an accessory app — keeps the menu open.
#[cfg(target_os = "macos")]
fn activate_app_for_menu() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
}

#[cfg(target_os = "macos")]
pub fn schedule_show_menu(app: &AppHandle) {
    use std::time::Duration;
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(15));
        let popup = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            activate_app_for_menu();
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
    activate_app_for_menu();
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_for_combo_uses_muda_tokens() {
        let shortcut = Shortcut::parse("Ctrl+Shift+Space").unwrap();
        assert_eq!(accelerator_for(&shortcut).as_deref(), Some("Ctrl+Shift+Space"));

        let toggle = Shortcut::parse("Ctrl+Alt+Space").unwrap();
        let rendered = accelerator_for(&toggle).unwrap();
        assert!(rendered.starts_with("Ctrl+"), "{rendered}");
        assert!(rendered.ends_with("+Space"), "{rendered}");

        let letter = Shortcut::parse("Ctrl+Shift+A").unwrap();
        assert_eq!(accelerator_for(&letter).as_deref(), Some("Ctrl+Shift+A"));
    }

    #[test]
    fn accelerator_for_skips_modifier_only_and_right_handed() {
        assert_eq!(accelerator_for(&Shortcut::parse("Right Ctrl").unwrap()), None);
        assert_eq!(accelerator_for(&Shortcut::parse("Right Ctrl+Space").unwrap()), None);
    }
}
