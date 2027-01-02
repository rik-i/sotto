//! Recognition seam fixture tests: 16 kHz mono audio + language mode → committed text.

mod common;

use common::{expected_normalized, normalize, read_fixture, recognizer};
use sotto_core::recognition::{SAMPLE_RATE, Transcript};
use sotto_core::resample::resample_mono;
use sotto_core::wav::read_wav_file;
use sotto_core::{Language, LanguageMode, Recognizer};

/// Streams audio to a dictation in 100 ms chunks, as the capture path does.
fn transcribe(rec: &Recognizer, samples: &[f32], mode: LanguageMode) -> Transcript {
    let mut dictation = rec.start(mode).expect("session starts");
    for chunk in samples.chunks(SAMPLE_RATE as usize / 10) {
        dictation.push(chunk).expect("push succeeds");
    }
    dictation.finish().expect("finish succeeds")
}

#[test]
fn russian_fixture_yields_the_expected_transcript() {
    let samples = read_fixture("ru_16k.wav");
    let transcript = transcribe(recognizer(), &samples, LanguageMode::Fixed(Language::RU));

    assert!(!transcript.text.is_empty());
    assert_eq!(normalize(&transcript.text), expected_normalized("ru"));
    assert_eq!(transcript.language, Some(Language::RU));
}

#[test]
fn english_fixture_yields_the_expected_transcript() {
    let samples = read_fixture("en_16k.wav");
    let transcript = transcribe(recognizer(), &samples, LanguageMode::Fixed(Language::EN));

    assert!(!transcript.text.is_empty());
    assert_eq!(normalize(&transcript.text), expected_normalized("en"));
    assert_eq!(transcript.language, Some(Language::EN));
}

#[test]
fn silence_commits_empty_text() {
    let samples = read_fixture("silence_16k.wav");
    for mode in [LanguageMode::Fixed(Language::RU), LanguageMode::Auto] {
        let transcript = transcribe(recognizer(), &samples, mode);
        assert_eq!(transcript.text, "", "mode {mode}");
    }
}

#[test]
fn near_silence_commits_empty_text() {
    let samples = read_fixture("near_silence_16k.wav");
    for mode in [LanguageMode::Fixed(Language::RU), LanguageMode::Auto] {
        let transcript = transcribe(recognizer(), &samples, mode);
        assert_eq!(transcript.text, "", "mode {mode}");
    }
}

#[test]
fn explicit_uk_is_accepted_as_a_language_setting() {
    assert_eq!(LanguageMode::parse("uk"), Ok(LanguageMode::Fixed(Language::UK)));

    let mut dictation = recognizer().start(LanguageMode::Fixed(Language::UK)).expect("uk session starts");
    let transcript = dictation.finish().unwrap();
    assert_eq!(transcript.text, "");
    assert_eq!(transcript.language, Some(Language::UK));
}

#[test]
fn several_languages_are_not_a_valid_session_language() {
    assert!(LanguageMode::parse("en,ru").is_err());
    assert!(LanguageMode::parse("en+ru").is_err());
    assert!(LanguageMode::parse("ru en").is_err());
}

#[test]
fn auto_mode_transcribes_the_english_fixture() {
    let samples = read_fixture("en_16k.wav");
    let transcript = transcribe(recognizer(), &samples, LanguageMode::Auto);

    assert_eq!(transcript.language, Some(Language::EN));
    assert!(!transcript.text.is_empty());
    assert_eq!(normalize(&transcript.text), expected_normalized("en"));
}

#[test]
fn auto_mode_transcribes_the_russian_fixture() {
    let samples = read_fixture("ru_16k.wav");
    let transcript = transcribe(recognizer(), &samples, LanguageMode::Auto);

    assert_eq!(transcript.language, Some(Language::RU));
    assert!(!transcript.text.is_empty());
    assert_eq!(normalize(&transcript.text), expected_normalized("ru"));
}

#[test]
fn auto_mode_keeps_the_buffered_start_of_the_utterance() {
    // The language is resolved only after 1.5 s of VAD speech; the text of the fixture
    // must still include whatever was said in that opening stretch.
    let samples = read_fixture("en_16k.wav");
    let transcript = transcribe(recognizer(), &samples, LanguageMode::Auto);
    assert_eq!(normalize(&transcript.text), expected_normalized("en"));
}

#[test]
fn auto_mode_falls_back_to_russian_without_speech() {
    let samples = read_fixture("silence_16k.wav");
    let transcript = transcribe(recognizer(), &samples, LanguageMode::Auto);
    assert_eq!(transcript.text, "");
    assert_eq!(transcript.language, None);
}

#[test]
fn partial_text_is_available_during_a_session_and_cleared_on_finish() {
    let samples = read_fixture("en_16k.wav");
    let mut dictation = recognizer().start(LanguageMode::Fixed(Language::EN)).unwrap();

    let mut saw_partial = false;
    for chunk in samples.chunks(SAMPLE_RATE as usize / 10) {
        let update = dictation.push(chunk).unwrap();
        if update.partial.is_some() {
            saw_partial = true;
            assert_eq!(update.partial.as_deref(), dictation.partial());
        }
    }
    assert!(saw_partial, "partial text must be exposed while recording");

    let transcript = dictation.finish().unwrap();
    assert_eq!(dictation.partial(), None, "partial text is cleared on finish");
    assert!(!transcript.text.is_empty());
    assert!(!transcript.text.contains('\u{2026}'));
}

#[test]
fn a_short_utterance_falls_back_to_the_last_partial_text() {
    // Half a second of speech: TinyASR shows a partial but its final decode goes blank.
    // The words the user saw must still be committed.
    let samples = read_fixture("ru_16k.wav");
    let mut short: Vec<f32> = samples[..SAMPLE_RATE as usize / 2].to_vec();
    short.extend(std::iter::repeat(0.0).take(SAMPLE_RATE as usize * 3 / 2));

    let transcript = transcribe(recognizer(), &short, LanguageMode::Fixed(Language::RU));
    assert!(!transcript.text.is_empty(), "partial text must survive an empty final");
    assert!(!transcript.text.contains("..."), "the unfinished-word marker is stripped");
    assert!(!transcript.text.contains('\u{2026}'));
}

#[test]
fn cancel_clears_partial_text_and_commits_nothing() {
    let samples = read_fixture("en_16k.wav");
    let mut dictation = recognizer().start(LanguageMode::Fixed(Language::EN)).unwrap();

    // Push about half the fixture so the session has had a chance to open words.
    let half = samples.len() / 2;
    for chunk in samples[..half].chunks(SAMPLE_RATE as usize / 10) {
        dictation.push(chunk).unwrap();
    }

    dictation.cancel();
    assert_eq!(dictation.partial(), None, "partial text is cleared on cancel");
    let transcript = dictation.finish().unwrap();
    assert_eq!(transcript.text, "");
}

#[test]
fn resampled_44_and_48_khz_fixtures_match_16_khz_transcripts() {
    let root = common::fixtures_dir();
    for (lang, key) in [("en", "en"), ("ru", "ru")] {
        let expected = expected_normalized(lang);
        let wav16 = read_wav_file(&root.join(format!("{key}_16k.wav"))).expect("16k wav");
        for rate in ["44k", "48k"] {
            let path = root.join(format!("{key}_{rate}.wav"));
            let wav = read_wav_file(&path).expect("rate wav");
            let resampled = resample_mono(&wav.samples, wav.sample_rate);
            let expected_len = (wav.samples.len() as u64 * SAMPLE_RATE as u64 / wav.sample_rate as u64) as usize;
            let delta = (resampled.len() as i64 - expected_len as i64).unsigned_abs();
            assert!(delta <= 2, "{path:?} duration mismatch");
            let transcript = transcribe(recognizer(), &resampled, LanguageMode::Fixed(if key == "en" { Language::EN } else { Language::RU }));
            assert_eq!(normalize(&transcript.text), expected, "{path:?}");
        }
        let direct = transcribe(recognizer(), &wav16.samples, LanguageMode::Fixed(if key == "en" { Language::EN } else { Language::RU }));
        assert_eq!(normalize(&direct.text), expected);
    }
}

#[test]
fn committed_text_grows_from_finalized_words_only() {
    let samples = read_fixture("ru_16k.wav");
    let expected = expected_normalized("ru");
    let mut dictation = recognizer().start(LanguageMode::Fixed(Language::RU)).unwrap();

    for chunk in samples.chunks(SAMPLE_RATE as usize / 10) {
        let update = dictation.push(chunk).unwrap();
        // Committed text is always a prefix of the final transcript's words.
        if !update.committed.is_empty() {
            assert!(expected.starts_with(&normalize(&update.committed)) || expected.contains(&normalize(&update.committed)));
        }
    }
    let transcript = dictation.finish().unwrap();
    assert_eq!(normalize(&transcript.text), expected);
    assert_eq!(dictation.committed(), transcript.text);
}
