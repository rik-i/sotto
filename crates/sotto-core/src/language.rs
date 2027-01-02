//! The recognition-language catalog and the automatic-language resolver.
//!
//! Every language TinyASR ships is one entry in the catalog below: the model code the
//! recognizer accepts (`ru`, `de`, `zh-Hans`, `uz-Cyrl`, …), the `.tzf` pack that holds
//! it, and the string-catalog key of its label. Several codes can share one pack
//! (`fr` and `de` live in `fr-de.tzf`).

use std::fmt;

/// One recognition language from the TinyASR catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Language {
    code: &'static str,
    pack: &'static str,
    label_key: &'static str,
    no_space: bool,
}

macro_rules! language_catalog {
    ($( $const_name:ident => ($code:literal, $pack:literal, $no_space:literal) ),* $(,)?) => {
        impl Language {
            $(
                pub const $const_name: Language = Language {
                    code: $code,
                    pack: $pack,
                    label_key: concat!("language.", $code),
                    no_space: $no_space,
                };
            )*

            /// Every recognition language, in a stable order.
            ///
            /// A plain code always precedes its variants (`ar` before `ar-EG`, `sr` before
            /// `sr_latn`, …), so TinyLID's answer for the plain language picks it.
            pub const ALL: &'static [Language] = &[ $( Language::$const_name ),* ];

            /// Every catalog code, handed to TinyLID for automatic detection.
            pub const CODES: &'static [&'static str] = &[ $( $code ),* ];
        }
    };
}

// The `no_space` flag marks languages written without spaces between words: a trailing
// space after dictation is skipped for them even when `append_space` is on.
language_catalog! {
    // en-ru-uk.tzf
    EN => ("en", "en-ru-uk.tzf", false),
    RU => ("ru", "en-ru-uk.tzf", false),
    UK => ("uk", "en-ru-uk.tzf", false),

    // en-es-it-pt.tzf
    ES => ("es", "en-es-it-pt.tzf", false),
    IT => ("it", "en-es-it-pt.tzf", false),
    PT => ("pt", "en-es-it-pt.tzf", false),

    // uz.tzf
    UZ_LATN => ("uz-Latn", "uz.tzf", false),
    UZ_LATIN_RUSSIAN => ("uz-Latin-Russian", "uz.tzf", false),
    UZ_CYRL => ("uz-Cyrl", "uz.tzf", false),

    // fa.tzf
    FA => ("fa", "fa.tzf", false),

    // en-km.tzf
    KM => ("km", "en-km.tzf", true),

    // ar.tzf
    AR => ("ar", "ar.tzf", false),
    AR_EG => ("ar-EG", "ar.tzf", false),
    AR_LEVANTINE => ("ar-Levantine", "ar.tzf", false),
    AR_GULF => ("ar-Gulf", "ar.tzf", false),
    AR_IQ => ("ar-IQ", "ar.tzf", false),
    AR_MA => ("ar-MA", "ar.tzf", false),
    AR_DZ => ("ar-DZ", "ar.tzf", false),
    AR_TN => ("ar-TN", "ar.tzf", false),
    AR_LY => ("ar-LY", "ar.tzf", false),
    AR_SD => ("ar-SD", "ar.tzf", false),
    AR_YE => ("ar-YE", "ar.tzf", false),
    AR_MR => ("ar-MR", "ar.tzf", false),

    // id-ms.tzf
    ID => ("id", "id-ms.tzf", false),
    MS => ("ms", "id-ms.tzf", false),

    // fr-de.tzf
    FR => ("fr", "fr-de.tzf", false),
    DE => ("de", "fr-de.tzf", false),

    // zh.tzf
    ZH_HANS => ("zh-Hans", "zh.tzf", true),
    ZH_HANT => ("zh-Hant", "zh.tzf", true),

    // tr-az.tzf
    TR => ("tr", "tr-az.tzf", false),
    AZ => ("az", "tr-az.tzf", false),

    // hi-mr-ur.tzf
    HI => ("hi", "hi-mr-ur.tzf", false),
    HI_DEVA => ("hi-Deva", "hi-mr-ur.tzf", false),
    MR => ("mr", "hi-mr-ur.tzf", false),
    MR_DEVA => ("mr-Deva", "hi-mr-ur.tzf", false),
    UR => ("ur", "hi-mr-ur.tzf", false),

    // pl-cs-sk.tzf
    PL => ("pl", "pl-cs-sk.tzf", false),
    CS => ("cs", "pl-cs-sk.tzf", false),
    SK => ("sk", "pl-cs-sk.tzf", false),

    // bg-sr-hr-bs-sl-mk.tzf
    BG => ("bg", "bg-sr-hr-bs-sl-mk.tzf", false),
    SR => ("sr", "bg-sr-hr-bs-sl-mk.tzf", false),
    SR_LATN => ("sr_latn", "bg-sr-hr-bs-sl-mk.tzf", false),
    HR => ("hr", "bg-sr-hr-bs-sl-mk.tzf", false),
    BS => ("bs", "bg-sr-hr-bs-sl-mk.tzf", false),
    SL => ("sl", "bg-sr-hr-bs-sl-mk.tzf", false),
    MK => ("mk", "bg-sr-hr-bs-sl-mk.tzf", false),

    // ko.tzf, vi.tzf
    KO => ("ko", "ko.tzf", false),
    VI => ("vi", "vi.tzf", false),

    // nl-sv-no-da-is-af.tzf
    NL => ("nl", "nl-sv-no-da-is-af.tzf", false),
    SV => ("sv", "nl-sv-no-da-is-af.tzf", false),
    NO_BOKMAL => ("no-Bokmål", "nl-sv-no-da-is-af.tzf", false),
    NO_NYNORSK => ("no-Nynorsk", "nl-sv-no-da-is-af.tzf", false),
    DA => ("da", "nl-sv-no-da-is-af.tzf", false),
    IS => ("is", "nl-sv-no-da-is-af.tzf", false),
    AF => ("af", "nl-sv-no-da-is-af.tzf", false),

    // ja.tzf
    JA => ("ja", "ja.tzf", true),
    JA_HIRA => ("ja-Hira", "ja.tzf", true),
    JA_KANA => ("ja-Kana", "ja.tzf", true),

    // he.tzf
    HE => ("he", "he.tzf", false),

    // kk-ky.tzf
    KK => ("kk", "kk-ky.tzf", false),
    KY => ("ky", "kk-ky.tzf", false),

    // th-lo.tzf
    TH => ("th", "th-lo.tzf", true),
    LO => ("lo", "th-lo.tzf", true),

    // my.tzf
    MY => ("my", "my.tzf", true),

    // gu-bn-pa-si-or-as.tzf (Bengali has its own pack, bn.tzf)
    GU => ("gu", "gu-bn-pa-si-or-as.tzf", false),
    PA => ("pa", "gu-bn-pa-si-or-as.tzf", false),
    SI => ("si", "gu-bn-pa-si-or-as.tzf", false),
    OR => ("or", "gu-bn-pa-si-or-as.tzf", false),
    AS => ("as", "gu-bn-pa-si-or-as.tzf", false),

    // ta-te-kn-ml.tzf
    TA => ("ta", "ta-te-kn-ml.tzf", false),
    TE => ("te", "ta-te-kn-ml.tzf", false),
    KN => ("kn", "ta-te-kn-ml.tzf", false),
    ML => ("ml", "ta-te-kn-ml.tzf", false),

    // hu-fi-et.tzf
    HU => ("hu", "hu-fi-et.tzf", false),
    FI => ("fi", "hu-fi-et.tzf", false),
    ET => ("et", "hu-fi-et.tzf", false),

    // ro-sq.tzf
    RO => ("ro", "ro-sq.tzf", false),
    SQ => ("sq", "ro-sq.tzf", false),

    // el.tzf
    EL => ("el", "el.tzf", false),

    // ka-hy.tzf
    KA => ("ka", "ka-hy.tzf", false),
    HY => ("hy", "ka-hy.tzf", false),

    // yue.tzf
    YUE => ("yue", "yue.tzf", true),

    // lt-lv.tzf
    LT => ("lt", "lt-lv.tzf", false),
    LV => ("lv", "lt-lv.tzf", false),

    // ku.tzf
    KU_KURMANJI => ("ku-Kurmanji", "ku.tzf", false),
    KU_SORANI => ("ku-Sorani", "ku.tzf", false),

    // tt-ba.tzf
    TT => ("tt", "tt-ba.tzf", false),
    BA => ("ba", "tt-ba.tzf", false),

    // mn, tg, tk, am, be
    MN => ("mn", "mn.tzf", false),
    TG => ("tg", "tg.tzf", false),
    TK => ("tk", "tk.tzf", false),
    AM => ("am", "am.tzf", false),
    BE => ("be", "be.tzf", false),

    // bn.tzf
    BN => ("bn", "bn.tzf", false),
}

impl Language {
    /// The model code TinyASR accepts (`ru`, `de`, `zh-Hans`, …).
    pub fn code(self) -> &'static str {
        self.code
    }

    /// The `.tzf` pack file that holds this language.
    pub fn pack(self) -> &'static str {
        self.pack
    }

    /// The string-catalog key of the language's label (`language.ru`, …).
    pub fn label_key(self) -> &'static str {
        self.label_key
    }

    /// True for languages written without spaces between words (Chinese, Japanese, Thai,
    /// Lao, Khmer, Burmese, Cantonese): no trailing space is added for them.
    pub fn no_space(self) -> bool {
        self.no_space
    }

    /// Parses one of the catalog codes; anything else is `None`.
    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL.iter().copied().find(|l| l.code == code)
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
    pub const DEFAULT: LanguageMode = LanguageMode::Fixed(Language::RU);

    /// Parses a stored setting: a catalog code (`ru`, `de`, `zh-Hans`, …) or `auto`.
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
            "unsupported language setting {:?}: expected a catalog language code or auto",
            self.0
        )
    }
}

impl std::error::Error for LanguageError {}

/// Language tried when TinyLID has no answer for the buffered audio.
pub const AUTO_FALLBACK: Language = Language::RU;

/// Turns TinyLID's answer into the single language a session will recognize in.
///
/// Only codes from the catalog are accepted; no answer, or an unknown code, falls back to
/// Russian.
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
    fn catalog_codes_are_unique_and_non_empty() {
        let mut seen = std::collections::BTreeSet::new();
        for lang in Language::ALL {
            assert!(!lang.code().is_empty());
            assert!(seen.insert(lang.code()), "duplicate code {}", lang.code());
            assert_eq!(lang.label_key(), format!("language.{}", lang.code()));
            assert!(lang.pack().ends_with(".tzf"), "{} pack", lang.code());
        }
        assert_eq!(Language::ALL.len(), Language::CODES.len());
        for (lang, code) in Language::ALL.iter().zip(Language::CODES) {
            assert_eq!(lang.code(), *code);
        }
    }

    #[test]
    fn several_codes_can_share_a_pack() {
        assert_eq!(Language::EN.pack(), "en-ru-uk.tzf");
        assert_eq!(Language::RU.pack(), "en-ru-uk.tzf");
        assert_eq!(Language::DE.pack(), "fr-de.tzf");
        assert_eq!(Language::FR.pack(), Language::DE.pack());
        assert_ne!(Language::EN.pack(), Language::DE.pack());
        // Bengali has its own pack even though the Indic pack also lists the code.
        assert_eq!(Language::BN.pack(), "bn.tzf");
        for lang in Language::ALL {
            assert_eq!(Language::from_code(lang.code()), Some(*lang));
        }
    }

    #[test]
    fn parse_accepts_catalog_codes_and_auto() {
        assert_eq!(LanguageMode::parse("ru"), Ok(LanguageMode::Fixed(Language::RU)));
        assert_eq!(LanguageMode::parse("en"), Ok(LanguageMode::Fixed(Language::EN)));
        assert_eq!(LanguageMode::parse("uk"), Ok(LanguageMode::Fixed(Language::UK)));
        assert_eq!(LanguageMode::parse("de"), Ok(LanguageMode::Fixed(Language::DE)));
        assert_eq!(LanguageMode::parse("zh-Hans"), Ok(LanguageMode::Fixed(Language::ZH_HANS)));
        assert_eq!(LanguageMode::parse("uz-Cyrl"), Ok(LanguageMode::Fixed(Language::UZ_CYRL)));
        assert_eq!(LanguageMode::parse("auto"), Ok(LanguageMode::Auto));
    }

    #[test]
    fn parse_rejects_several_languages_and_unknown_values() {
        assert!(LanguageMode::parse("en,ru").is_err());
        assert!(LanguageMode::parse("en ru").is_err());
        assert!(LanguageMode::parse("xx").is_err());
        assert!(LanguageMode::parse("").is_err());
        assert!(LanguageMode::parse("Auto").is_err());
        assert!(LanguageMode::parse("RU").is_err());
    }

    #[test]
    fn mode_displays_the_stored_setting() {
        assert_eq!(LanguageMode::DEFAULT.to_string(), "ru");
        assert_eq!(LanguageMode::Auto.to_string(), "auto");
        assert_eq!(LanguageMode::Fixed(Language::UK).to_string(), "uk");
        assert_eq!(LanguageMode::Fixed(Language::DE).to_string(), "de");
        assert_eq!(LanguageMode::Fixed(Language::ZH_HANT).to_string(), "zh-Hant");
    }

    #[test]
    fn resolver_picks_the_detected_code() {
        assert_eq!(resolve_auto_language(Some(("en", 0.91))), Language::EN);
        assert_eq!(resolve_auto_language(Some(("ru", 0.77))), Language::RU);
        assert_eq!(resolve_auto_language(Some(("uk", 0.60))), Language::UK);
        assert_eq!(resolve_auto_language(Some(("de", 0.98))), Language::DE);
        assert_eq!(resolve_auto_language(None), Language::RU);
    }

    #[test]
    fn resolver_falls_back_to_russian_for_an_unknown_code() {
        assert_eq!(resolve_auto_language(Some(("xx", 0.99))), Language::RU);
    }

    #[test]
    fn languages_without_word_spaces_are_marked() {
        for lang in [Language::ZH_HANS, Language::ZH_HANT, Language::YUE, Language::JA, Language::TH, Language::LO, Language::KM, Language::MY] {
            assert!(lang.no_space(), "{}", lang.code());
        }
        for lang in [Language::EN, Language::RU, Language::DE, Language::KO] {
            assert!(!lang.no_space(), "{}", lang.code());
        }
    }
}
