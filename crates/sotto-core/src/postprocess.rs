//! Committed-text post-processing: optional trailing space.

use crate::language::Language;
use crate::settings::Settings;

/// Applies the `append_space` setting to committed text. Partial text is never passed here.
///
/// Languages written without spaces between words (Chinese, Japanese, Cantonese, Thai, Lao,
/// Khmer, Burmese) never get the trailing space, whichever mode was used.
pub fn postprocess(text: &str, settings: &Settings, language: Option<Language>) -> String {
    let mut out = text.to_owned();
    if settings.append_space && !language.is_some_and(|lang| lang.no_space()) {
        append_space_if_needed(&mut out);
    }
    out
}

fn append_space_if_needed(text: &mut String) {
    if text.is_empty() {
        return;
    }
    if text.chars().last().is_some_and(|c| c.is_whitespace()) {
        return;
    }
    text.push(' ');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_space_only_on_non_empty_without_trailing_whitespace() {
        let mut s = Settings::default();
        s.append_space = true;
        assert_eq!(postprocess("", &s, Some(Language::EN)), "");
        assert_eq!(postprocess("hi", &s, Some(Language::EN)), "hi ");
        assert_eq!(postprocess("hi ", &s, Some(Language::EN)), "hi ");
        assert_eq!(postprocess("hi", &s, None), "hi ");
    }

    #[test]
    fn without_append_space_text_is_unchanged() {
        let s = Settings::default();
        assert_eq!(postprocess("привет", &s, Some(Language::RU)), "привет");
        assert_eq!(postprocess("привет", &s, Some(Language::JA)), "привет");
    }

    #[test]
    fn languages_without_word_spaces_get_no_trailing_space() {
        let mut s = Settings::default();
        s.append_space = true;
        assert_eq!(postprocess("你好", &s, Some(Language::ZH_HANS)), "你好");
        assert_eq!(postprocess("こんにちは", &s, Some(Language::JA)), "こんにちは");
        assert_eq!(postprocess("สวัสดี", &s, Some(Language::TH)), "สวัสดี");
        assert_eq!(postprocess("你好", &s, Some(Language::ZH_HANT)), "你好");
        assert_eq!(postprocess("hello", &s, Some(Language::DE)), "hello ");
    }
}
