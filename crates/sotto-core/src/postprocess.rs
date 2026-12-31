//! Committed-text post-processing: optional trailing space.

use crate::settings::Settings;

/// Applies the `append_space` setting to committed text. Partial text is never passed here.
pub fn postprocess(text: &str, settings: &Settings) -> String {
    let mut out = text.to_owned();
    if settings.append_space {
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
        assert_eq!(postprocess("", &s), "");
        assert_eq!(postprocess("hi", &s), "hi ");
        assert_eq!(postprocess("hi ", &s), "hi ");
    }

    #[test]
    fn without_append_space_text_is_unchanged() {
        let s = Settings::default();
        assert_eq!(postprocess("привет", &s), "привет");
    }
}
