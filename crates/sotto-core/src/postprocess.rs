//! Committed-text post-processing: replacements, then append space.

use crate::settings::{Replacement, Settings};

/// Applies settings replacements and `append_space` to committed text. Partial text is never passed here.
pub fn postprocess(text: &str, settings: &Settings) -> String {
    let mut out = apply_replacements(text, &settings.replacements);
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

fn apply_replacements(text: &str, replacements: &[Replacement]) -> String {
    if replacements.is_empty() {
        return text.to_owned();
    }
    let mut entries: Vec<_> = replacements
        .iter()
        .filter(|r| !r.from.trim().is_empty())
        .collect();
    entries.sort_by_key(|a| std::cmp::Reverse(a.from.len()));

    let mut out = text.to_owned();
    for replacement in entries {
        if replacement.from.contains(' ') {
            out = replace_phrase_once(&out, &replacement.from, &replacement.to);
        } else {
            out = replace_whole_words_once(&out, &replacement.from, &replacement.to);
        }
    }
    out
}

fn replace_phrase_once(haystack: &str, from: &str, to: &str) -> String {
    let lower: String = haystack.to_lowercase();
    let from_lower = from.to_lowercase();
    let Some(at) = lower.find(&from_lower) else {
        return haystack.to_owned();
    };
    let mut out = String::with_capacity(haystack.len().saturating_sub(from.len()).saturating_add(to.len()));
    out.push_str(&haystack[..at]);
    out.push_str(to);
    out.push_str(&haystack[at + from.len()..]);
    out
}

fn replace_whole_words_once(haystack: &str, from: &str, to: &str) -> String {
    let from_lower = from.to_lowercase();
    let mut out = String::new();
    let mut rest = haystack;
    let mut replaced = false;
    while !rest.is_empty() {
        let Some((word, tail)) = next_word_span(rest) else {
            out.push_str(rest);
            break;
        };
        if !replaced && word.to_lowercase() == from_lower {
            out.push_str(to);
            replaced = true;
        } else {
            out.push_str(word);
        }
        out.push_str(tail);
        rest = &rest[word.len() + tail.len()..];
    }
    out
}

fn next_word_span(text: &str) -> Option<(&str, &str)> {
    let start = text.find(|c: char| c.is_alphanumeric())?;
    let end = text[start..]
        .find(|c: char| !c.is_alphanumeric())
        .map(|i| start + i)
        .unwrap_or(text.len());
    let tail_start = end;
    let tail_end = text[tail_start..]
        .find(|c: char| c.is_alphanumeric())
        .map(|i| tail_start + i)
        .unwrap_or(text.len());
    Some((&text[start..end], &text[tail_start..tail_end]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Replacement, Settings};

    #[test]
    fn append_space_only_on_non_empty_without_trailing_whitespace() {
        let mut s = Settings::default();
        s.append_space = true;
        assert_eq!(postprocess("", &s), "");
        assert_eq!(postprocess("hi", &s), "hi ");
        assert_eq!(postprocess("hi ", &s), "hi ");
    }

    #[test]
    fn replacements_are_longest_first_once_per_entry() {
        let mut s = Settings::default();
        s.replacements = vec![
            Replacement { from: "a".into(), to: "z".into() },
            Replacement { from: "a b".into(), to: "phrase".into() },
        ];
        assert_eq!(postprocess("say a b today", &s), "say phrase today");
        assert_eq!(postprocess("a alone", &s), "z alone");
    }

    #[test]
    fn whole_word_replacement_is_case_insensitive() {
        let mut s = Settings::default();
        s.replacements = vec![Replacement { from: "Hello".into(), to: "Hi".into() }];
        assert_eq!(postprocess("hello there", &s), "Hi there");
    }

    #[test]
    fn empty_replacement_deletes_match() {
        let mut s = Settings::default();
        s.replacements = vec![Replacement { from: "um".into(), to: String::new() }];
        assert_eq!(postprocess("well um ok", &s), "well  ok");
    }
}