//! Recognition language settings and the automatic-language resolver.

use std::fmt;

/// A single recognition language the `en-ru-uk` pack understands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Language {
    En,
    Ru,
    Uk,
}

impl Language {
    /// Every language the pack recognizes, in a stable order.
    pub const ALL: [Language; 3] = [Language::En, Language::Ru, Language::Uk];

    /// The codes TinyLID is restricted to and the TinyASR session accepts.
    pub const CODES: [&'static str; 3] = ["en", "ru", "uk"];

    pub fn code(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Ru => "ru",
            Language::Uk => "uk",
        }
    }

    /// Parses one of the codes in [`Language::CODES`]; anything else is `None`.
    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL.into_iter().find(|l| l.code() == code)
    }
}

/// Language setting: one fixed language, or automatic detection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LanguageMode {
    Fixed(Language),
    Auto,
}

impl LanguageMode {
    /// The settings default, Russian.
    pub const DEFAULT: LanguageMode = LanguageMode::Fixed(Language::Ru);

    /// Parses a stored setting: `en`, `ru`, `uk`, or `auto`.
    ///
    /// A list such as `en,ru` is rejected: a dictation session recognizes in exactly one
    /// language.
    pub fn parse(value: &str) -> Result<LanguageMode, LanguageError> {
        match value {
            "auto" => Ok(LanguageMode::Auto),
            _ => Language::from_code(value)
                .map(LanguageMode::Fixed)
                .ok_or_else(|| LanguageError(value.to_owned())),
        }
    }

    /// The language as the model code, or `None` for automatic mode before it is resolved.
    pub fn code(self) -> Option<&'static str> {
        match self {
            LanguageMode::Fixed(l) => Some(l.code()),
            LanguageMode::Auto => None,
        }
    }
}

impl fmt::Display for LanguageMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LanguageMode::Fixed(l) => f.write_str(l.code()),
            LanguageMode::Auto => f.write_str("auto"),
        }
    }
}

/// The language setting or the model's answer was not an accepted value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanguageError(pub String);

impl fmt::Display for LanguageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unsupported language setting {:?}: expected en, ru, uk, or auto",
            self.0
        )
    }
}

impl std::error::Error for LanguageError {}

/// Language tried when TinyLID has no answer for the buffered audio.
pub const AUTO_FALLBACK: Language = Language::Ru;

/// Turns TinyLID's answer into the single language a session will recognize in.
///
/// Only `en`, `ru`, and `uk` are accepted; no answer, or a code outside that set, falls
/// back to Russian.
pub fn resolve_auto_language(detected: Option<(&str, f32)>) -> Language {
    match detected {
        Some((code, _)) => Language::from_code(code).unwrap_or(AUTO_FALLBACK),
        None => AUTO_FALLBACK,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_accepts_the_four_settings() {
        assert_eq!(LanguageMode::parse("ru"), Ok(LanguageMode::Fixed(Language::Ru)));
        assert_eq!(LanguageMode::parse("en"), Ok(LanguageMode::Fixed(Language::En)));
        assert_eq!(LanguageMode::parse("uk"), Ok(LanguageMode::Fixed(Language::Uk)));
        assert_eq!(LanguageMode::parse("auto"), Ok(LanguageMode::Auto));
    }

    #[test]
    fn parse_rejects_several_languages_and_unknown_values() {
        assert!(LanguageMode::parse("en,ru").is_err());
        assert!(LanguageMode::parse("en ru").is_err());
        assert!(LanguageMode::parse("de").is_err());
        assert!(LanguageMode::parse("").is_err());
        assert!(LanguageMode::parse("Auto").is_err());
    }

    #[test]
    fn mode_displays_the_stored_setting() {
        assert_eq!(LanguageMode::DEFAULT.to_string(), "ru");
        assert_eq!(LanguageMode::Auto.to_string(), "auto");
        assert_eq!(LanguageMode::Fixed(Language::Uk).to_string(), "uk");
    }

    #[test]
    fn resolver_picks_the_detected_code() {
        assert_eq!(resolve_auto_language(Some(("en", 0.91))), Language::En);
        assert_eq!(resolve_auto_language(Some(("ru", 0.77))), Language::Ru);
        assert_eq!(resolve_auto_language(Some(("uk", 0.60))), Language::Uk);
    }

    #[test]
    fn resolver_falls_back_to_russian_without_a_result() {
        assert_eq!(resolve_auto_language(None), Language::Ru);
    }

    #[test]
    fn resolver_falls_back_to_russian_for_a_code_outside_the_pack() {
        assert_eq!(resolve_auto_language(Some(("de", 0.99))), Language::Ru);
    }
}
