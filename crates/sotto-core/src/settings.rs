//! The persisted settings service.
//!
//! Settings live as a JSON file in the app data directory. Every field is parsed on its
//! own: a missing or invalid value falls back to its default (and the file is overwritten
//! with the defaults on the next save). A stored file whose two shortcuts are equal falls
//! back to the default toggle shortcut. Missing fields, wrong types, and unparseable JSON
//! all yield the defaults, so `Settings::from_json_str` never fails.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::language::LanguageMode;
use crate::paths;
use crate::shortcut::{self, Shortcut, ShortcutRole};

/// The interface language; independent of the recognition language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiLanguage {
    En,
    Ru,
}

impl UiLanguage {
    /// English is the default and is never detected from the OS locale.
    pub const DEFAULT: UiLanguage = UiLanguage::En;

    pub const ALL: [UiLanguage; 2] = [UiLanguage::En, UiLanguage::Ru];

    pub fn code(self) -> &'static str {
        match self {
            UiLanguage::En => "en",
            UiLanguage::Ru => "ru",
        }
    }

    pub fn parse(value: &str) -> Option<UiLanguage> {
        UiLanguage::ALL.into_iter().find(|l| l.code() == value)
    }
}

impl fmt::Display for UiLanguage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// One text-replacement entry: `from` is replaced by `to` in the committed text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

/// Everything the app persists between launches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Recognition language setting: `ru`, `en`, `uk`, or `auto`.
    pub language: LanguageMode,
    /// Interface language: `en` or `ru`.
    pub ui_language: UiLanguage,
    pub push_to_talk_shortcut: Shortcut,
    pub toggle_shortcut: Shortcut,
    /// Capture device id; `None` means the system default device.
    pub input_device: Option<String>,
    pub autostart: bool,
    pub sound_feedback: bool,
    pub overlay_enabled: bool,
    pub append_space: bool,
    pub replacements: Vec<Replacement>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: LanguageMode::DEFAULT,
            ui_language: UiLanguage::DEFAULT,
            push_to_talk_shortcut: shortcut::default_push_to_talk(),
            toggle_shortcut: shortcut::default_toggle(),
            input_device: None,
            autostart: false,
            sound_feedback: true,
            overlay_enabled: true,
            append_space: false,
            replacements: Vec::new(),
        }
    }
}

impl Settings {
    /// Adjusts shortcuts that do not work reliably on the running platform.
    pub fn repaired_for_platform(self) -> Settings {
        #[cfg(target_os = "macos")]
        {
            let mut settings = self;
            let defaults = Settings::default();
            if matches!(
                settings.push_to_talk_shortcut,
                Shortcut::ModifierOnly(_)
            ) {
                settings.push_to_talk_shortcut = defaults.push_to_talk_shortcut.clone();
            }
            let risky_toggle = settings.toggle_shortcut.to_string();
            if risky_toggle == "Option+Space" || matches!(settings.toggle_shortcut, Shortcut::ModifierOnly(_))
            {
                settings.toggle_shortcut = defaults.toggle_shortcut.clone();
            }
            if settings.toggle_shortcut == settings.push_to_talk_shortcut {
                settings.toggle_shortcut = defaults.toggle_shortcut.clone();
            }
            settings
        }
        #[cfg(not(target_os = "macos"))]
        {
            self
        }
    }

    /// Reads settings from a parsed JSON value, field by field.
    ///
    /// Anything missing, of the wrong type, or invalid falls back to its default.
    pub fn from_json_value(value: &Value) -> Settings {
        let defaults = Settings::default();
        let empty = Map::new();
        let object = value.as_object().unwrap_or(&empty);
        let get = |key: &str| object.get(key);

        let language = get("language")
            .and_then(Value::as_str)
            .and_then(|s| LanguageMode::parse(s).ok())
            .unwrap_or(defaults.language);

        let ui_language = get("ui_language")
            .and_then(Value::as_str)
            .and_then(UiLanguage::parse)
            .unwrap_or(defaults.ui_language);

        let push_to_talk_shortcut = parse_shortcut(
            get("push_to_talk_shortcut"),
            ShortcutRole::PushToTalk,
            defaults.push_to_talk_shortcut.clone(),
        );
        let mut toggle_shortcut = parse_shortcut(
            get("toggle_shortcut"),
            ShortcutRole::Toggle,
            defaults.toggle_shortcut.clone(),
        );
        // The two shortcuts must differ; on a clash the toggle falls back to its default.
        if toggle_shortcut == push_to_talk_shortcut {
            toggle_shortcut = defaults.toggle_shortcut.clone();
        }

        let input_device = match get("input_device") {
            Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => defaults.input_device.clone(),
        };

        let bool_or = |key: &str, default: bool| {
            get(key).and_then(Value::as_bool).unwrap_or(default)
        };

        let replacements = get("replacements")
            .and_then(Value::as_array)
            .map(|list| parse_replacements(list))
            .unwrap_or(defaults.replacements.clone());

        Settings {
            language,
            ui_language,
            push_to_talk_shortcut,
            toggle_shortcut,
            input_device,
            autostart: bool_or("autostart", defaults.autostart),
            sound_feedback: bool_or("sound_feedback", defaults.sound_feedback),
            overlay_enabled: bool_or("overlay_enabled", defaults.overlay_enabled),
            append_space: bool_or("append_space", defaults.append_space),
            replacements,
        }
    }

    /// Reads settings from JSON text; unparseable text yields the defaults.
    pub fn from_json_str(text: &str) -> Settings {
        match serde_json::from_str::<Value>(text) {
            Ok(value) => Settings::from_json_value(&value),
            Err(_) => Settings::default(),
        }
    }

    /// The settings as the JSON object that is written to disk.
    pub fn to_json_value(&self) -> Value {
        let mut object = Map::new();
        object.insert("language".into(), Value::String(self.language.to_string()));
        object.insert("ui_language".into(), Value::String(self.ui_language.to_string()));
        object.insert(
            "push_to_talk_shortcut".into(),
            Value::String(self.push_to_talk_shortcut.to_string()),
        );
        object.insert(
            "toggle_shortcut".into(),
            Value::String(self.toggle_shortcut.to_string()),
        );
        if let Some(device) = &self.input_device {
            object.insert("input_device".into(), Value::String(device.clone()));
        }
        object.insert("autostart".into(), Value::Bool(self.autostart));
        object.insert("sound_feedback".into(), Value::Bool(self.sound_feedback));
        object.insert("overlay_enabled".into(), Value::Bool(self.overlay_enabled));
        object.insert("append_space".into(), Value::Bool(self.append_space));
        let replacements = self
            .replacements
            .iter()
            .map(|r| {
                let mut entry = Map::new();
                entry.insert("from".into(), Value::String(r.from.clone()));
                entry.insert("to".into(), Value::String(r.to.clone()));
                Value::Object(entry)
            })
            .collect();
        object.insert("replacements".into(), Value::Array(replacements));
        Value::Object(object)
    }

    /// The settings as pretty JSON text.
    pub fn to_json_string(&self) -> String {
        serde_json::to_string_pretty(&self.to_json_value()).expect("settings serialize to JSON")
    }
}

fn parse_shortcut(value: Option<&Value>, role: ShortcutRole, default: Shortcut) -> Shortcut {
    value
        .and_then(Value::as_str)
        .and_then(|text| Shortcut::parse_for(text, role).ok())
        .unwrap_or(default)
}

/// Keeps well-formed entries with a non-empty `from`; everything else is dropped.
fn parse_replacements(list: &[Value]) -> Vec<Replacement> {
    list.iter()
        .filter_map(Value::as_object)
        .filter_map(|entry| {
            let from = entry.get("from")?.as_str()?;
            let to = entry.get("to")?.as_str()?;
            (!from.is_empty()).then(|| Replacement {
                from: from.to_owned(),
                to: to.to_owned(),
            })
        })
        .collect()
}

/// The settings file in the app data directory.
#[derive(Clone, Debug)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(path: impl Into<PathBuf>) -> SettingsStore {
        SettingsStore { path: path.into() }
    }

    /// The store at the platform's standard settings path.
    pub fn for_app() -> Option<SettingsStore> {
        paths::settings_path().map(SettingsStore::new)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads the file, falling back to defaults when it is missing or invalid.
    ///
    /// The fallbacks are not written back here; the next [`SettingsStore::save`]
    /// overwrites the file with the normalized values.
    pub fn load(&self) -> Settings {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => Settings::from_json_str(&text).repaired_for_platform(),
            Err(_) => Settings::default(),
        }
    }

    /// Loads settings and writes back when platform repair changed them.
    pub fn load_migrated(&self) -> Settings {
        let raw = match std::fs::read_to_string(&self.path) {
            Ok(text) => Settings::from_json_str(&text),
            Err(_) => return Settings::default(),
        };
        let fixed = raw.clone().repaired_for_platform();
        if fixed != raw {
            let _ = self.save(&fixed);
        }
        fixed
    }

    /// Writes the settings, creating the app data directory if needed.
    ///
    /// The file is written to a temporary sibling and renamed into place so a crash
    /// never leaves a half-written settings file.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut tmp = self.path.clone().into_os_string();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, settings.to_json_string())?;
        std::fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;
    use serde_json::json;

    fn parse(value: Value) -> Settings {
        Settings::from_json_value(&value)
    }

    #[test]
    fn defaults_match_the_documented_values() {
        let s = Settings::default();
        assert_eq!(s.language, LanguageMode::Fixed(Language::Ru));
        assert_eq!(s.ui_language, UiLanguage::En);
        assert_eq!(s.push_to_talk_shortcut.to_string(), "Ctrl+Shift+Space");
        let expected_toggle = if cfg!(target_os = "macos") {
            "Ctrl+Option+Space"
        } else {
            "Ctrl+Alt+Space"
        };
        assert_eq!(s.toggle_shortcut.to_string(), expected_toggle);
        assert_eq!(s.input_device, None);
        assert!(!s.autostart);
        assert!(s.sound_feedback);
        assert!(s.overlay_enabled);
        assert!(!s.append_space);
        assert!(s.replacements.is_empty());
    }

    #[test]
    fn empty_or_invalid_json_yields_defaults() {
        assert_eq!(Settings::from_json_str(""), Settings::default());
        assert_eq!(Settings::from_json_str("{not json"), Settings::default());
        assert_eq!(Settings::from_json_str("[]"), Settings::default());
        assert_eq!(Settings::from_json_str("null"), Settings::default());
        assert_eq!(Settings::from_json_str("{}"), Settings::default());
    }

    #[test]
    fn language_accepts_the_four_values_and_falls_back_to_russian() {
        assert_eq!(parse(json!({"language": "ru"})).language, LanguageMode::Fixed(Language::Ru));
        assert_eq!(parse(json!({"language": "en"})).language, LanguageMode::Fixed(Language::En));
        assert_eq!(parse(json!({"language": "uk"})).language, LanguageMode::Fixed(Language::Uk));
        assert_eq!(parse(json!({"language": "auto"})).language, LanguageMode::Auto);

        for bad in [json!({"language": "en,ru"}), json!({"language": "en+ru"}), json!({"language": "de"}), json!({"language": 7}), json!({"language": null}), json!({})] {
            assert_eq!(parse(bad).language, LanguageMode::Fixed(Language::Ru));
        }
    }

    #[test]
    fn ui_language_accepts_en_and_ru_and_defaults_to_en() {
        assert_eq!(parse(json!({"ui_language": "en"})).ui_language, UiLanguage::En);
        assert_eq!(parse(json!({"ui_language": "ru"})).ui_language, UiLanguage::Ru);
        for bad in [json!({"ui_language": "de"}), json!({"ui_language": "EN"}), json!({"ui_language": 1}), json!({})] {
            assert_eq!(parse(bad).ui_language, UiLanguage::En);
        }
    }

    #[test]
    fn recognition_language_and_ui_language_are_independent() {
        let s = parse(json!({"language": "en", "ui_language": "ru"}));
        assert_eq!(s.language, LanguageMode::Fixed(Language::En));
        assert_eq!(s.ui_language, UiLanguage::Ru);

        let s = parse(json!({"language": "ru", "ui_language": "en"}));
        assert_eq!(s.language, LanguageMode::Fixed(Language::Ru));
        assert_eq!(s.ui_language, UiLanguage::En);
    }

    #[test]
    fn shortcuts_parse_and_fall_back_when_invalid() {
        let s = parse(json!({
            "push_to_talk_shortcut": "Alt+Shift+R",
            "toggle_shortcut": "Right Alt",
        }));
        // A modifier-only value is rejected for toggle and falls back to the default.
        let ptt = if cfg!(target_os = "macos") {
            "Option+Shift+R"
        } else {
            "Alt+Shift+R"
        };
        assert_eq!(s.push_to_talk_shortcut.to_string(), ptt);
        assert_eq!(s.toggle_shortcut, shortcut::default_toggle());

        let s = parse(json!({
            "push_to_talk_shortcut": "Ctrl+Q",
            "toggle_shortcut": "Ctrl+W",
        }));
        assert_eq!(s.push_to_talk_shortcut.to_string(), "Ctrl+Q");
        assert_eq!(s.toggle_shortcut.to_string(), "Ctrl+W");

        for bad in [json!(42), json!("Ctrl+Banana"), json!("Esc"), json!("Space"), json!(null), json!("")] {
            let s = parse(json!({"push_to_talk_shortcut": bad, "toggle_shortcut": "Ctrl+W"}));
            assert_eq!(s.push_to_talk_shortcut, shortcut::default_push_to_talk());
            assert_eq!(s.toggle_shortcut.to_string(), "Ctrl+W");
        }
    }

    #[test]
    fn modifier_only_shortcut_is_accepted_for_push_to_talk() {
        let s = parse(json!({
            "push_to_talk_shortcut": "Right Option",
            "toggle_shortcut": "Ctrl+Alt+Space",
        }));
        assert_eq!(s.push_to_talk_shortcut.to_string(), "Right Option");
        let toggle = if cfg!(target_os = "macos") {
            "Ctrl+Option+Space"
        } else {
            "Ctrl+Alt+Space"
        };
        assert_eq!(s.toggle_shortcut.to_string(), toggle);
    }

    #[test]
    fn equal_shortcuts_fall_back_the_toggle_to_its_default() {
        let s = parse(json!({
            "push_to_talk_shortcut": "Ctrl+Shift+Space",
            "toggle_shortcut": "Ctrl+Shift+Space",
        }));
        assert_eq!(s.push_to_talk_shortcut.to_string(), "Ctrl+Shift+Space");
        assert_eq!(s.toggle_shortcut, shortcut::default_toggle());

        // Equality is judged on the parsed shortcut, not on the raw spelling.
        let s = parse(json!({
            "push_to_talk_shortcut": "Ctrl+Shift+Space",
            "toggle_shortcut": "Space+Shift+Ctrl",
        }));
        assert_eq!(s.toggle_shortcut, shortcut::default_toggle());
    }

    #[test]
    fn booleans_default_and_keep_explicit_values() {
        let s = parse(json!({}));
        assert_eq!(
            (s.autostart, s.sound_feedback, s.overlay_enabled, s.append_space),
            (false, true, true, false)
        );

        let s = parse(json!({
            "autostart": true,
            "sound_feedback": false,
            "overlay_enabled": false,
            "append_space": true,
        }));
        assert_eq!(
            (s.autostart, s.sound_feedback, s.overlay_enabled, s.append_space),
            (true, false, false, true)
        );

        let s = parse(json!({
            "autostart": "yes",
            "sound_feedback": 0,
            "overlay_enabled": null,
            "append_space": [],
        }));
        assert_eq!(
            (s.autostart, s.sound_feedback, s.overlay_enabled, s.append_space),
            (false, true, true, false)
        );
    }

    #[test]
    fn input_device_is_a_string_or_none() {
        assert_eq!(parse(json!({"input_device": "BuiltInMic"})).input_device.as_deref(), Some("BuiltInMic"));
        for missing in [json!({}), json!({"input_device": null}), json!({"input_device": ""}), json!({"input_device": 3})] {
            assert_eq!(parse(missing).input_device, None);
        }
    }

    #[test]
    fn replacements_keep_valid_entries_and_drop_empty_from() {
        let s = parse(json!({
            "replacements": [
                {"from": "sotto", "to": "Sotto"},
                {"from": "", "to": "x"},
                {"from": "delete me", "to": ""},
                {"from": "only from"},
                {"to": "no from"},
                "not an object",
                {"from": 5, "to": "x"},
            ]
        }));
        assert_eq!(
            s.replacements,
            vec![
                Replacement { from: "sotto".into(), to: "Sotto".into() },
                Replacement { from: "delete me".into(), to: String::new() },
            ]
        );

        assert!(parse(json!({"replacements": "nope"})).replacements.is_empty());
    }

    #[test]
    fn json_round_trip_keeps_every_field() {
        let settings = Settings {
            language: LanguageMode::Auto,
            ui_language: UiLanguage::Ru,
            push_to_talk_shortcut: Shortcut::parse("Right Ctrl").unwrap(),
            toggle_shortcut: Shortcut::parse("Ctrl+Alt+Space").unwrap(),
            input_device: Some("USB Mic".into()),
            autostart: true,
            sound_feedback: false,
            overlay_enabled: false,
            append_space: true,
            replacements: vec![Replacement { from: "a b".into(), to: "c".into() }],
        };
        let value = settings.to_json_value();
        for key in [
            "language",
            "ui_language",
            "push_to_talk_shortcut",
            "toggle_shortcut",
            "input_device",
            "autostart",
            "sound_feedback",
            "overlay_enabled",
            "append_space",
            "replacements",
        ] {
            assert!(value.get(key).is_some(), "missing {key}");
        }
        assert_eq!(value["replacements"][0], json!({"from": "a b", "to": "c"}));
        assert_eq!(Settings::from_json_value(&value), settings);
        assert_eq!(Settings::from_json_str(&settings.to_json_string()), settings);

        // The system default device is written as an absent key.
        let no_device = Settings::default().to_json_value();
        assert!(no_device.get("input_device").is_none());
    }

    #[test]
    fn store_loads_defaults_when_missing_and_overwrites_invalid_on_save() {
        let dir = std::env::temp_dir().join(format!(
            "sotto-settings-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let store = SettingsStore::new(dir.join("settings.json"));

        assert_eq!(store.load(), Settings::default());

        // A file with invalid values loads as defaults and the next save rewrites it.
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            store.path(),
            r#"{"language":"en,ru","ui_language":"de","push_to_talk_shortcut":"Escape","autostart":"yes"}"#,
        )
        .unwrap();
        let loaded = store.load();
        assert_eq!(loaded, Settings::default());
        store.save(&loaded).unwrap();

        let text = std::fs::read_to_string(store.path()).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["language"], "ru");
        assert_eq!(value["ui_language"], "en");
        assert_eq!(value["push_to_talk_shortcut"], "Ctrl+Shift+Space");
        assert_eq!(value["autostart"], false);

        let mut changed = loaded.clone();
        changed.ui_language = UiLanguage::Ru;
        changed.append_space = true;
        changed.input_device = Some("USB Mic".into());
        store.save(&changed).unwrap();
        assert_eq!(store.load(), changed);

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
