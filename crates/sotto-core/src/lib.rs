//! Headless core of Sotto, a desktop dictation app on top of TinyASR.
//!
//! The modules here are free of UI and OS integration so they can be tested directly:
//! language settings, the recognition seam (audio in, committed transcript out), a minimal
//! WAV reader for fixtures and the dev CLI, and the app data directory layout.

pub mod hotkey;
pub mod overlay_spectrum;
pub mod instance;
pub mod models;
pub mod language;
pub mod linux_tools;
pub mod paste;
pub mod postprocess;
pub mod resample;
pub mod paths;
pub mod recognition;
pub mod settings;
pub mod shortcut;
pub mod strings;
pub mod wav;

pub use language::{Language, LanguageError, LanguageMode, resolve_auto_language};
pub use recognition::{Dictation, Recognizer, RecognitionError, Transcript, Update};
pub use settings::{Replacement, Settings, SettingsStore, UiLanguage};
pub use shortcut::{Key, Modifier, ModifierPress, Shortcut, ShortcutError, ShortcutRole};
