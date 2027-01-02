//! The recognition seam: 16 kHz mono float audio and a language mode in, committed
//! transcript text out.
//!
//! [`Recognizer`] loads Silero VAD and (optionally) TinyLID once and reuses them for every
//! dictation; TinyASR recognition packs are loaded on first use, one per language pack, and
//! kept for later dictations. [`Recognizer::start`] opens one [`Dictation`] per
//! dictation: audio is pushed in as it arrives, committed and partial text are reported
//! through [`Update`]s, and [`Dictation::finish`] returns the committed transcript.
//!
//! A dictation is driven from one thread: the underlying TinyASR session is owned by the
//! [`Dictation`] and borrows the loaded models.

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tinyasr::{Event, Models, Options, Session, Vad, VadState, Word};
use tinyasr::lid;

use crate::language::{Language, LanguageMode, resolve_auto_language};

/// File name of the TinyASR `en-ru-uk` recognition pack (the core pack installed with the app).
pub const ASR_FILE: &str = "en-ru-uk.tzf";
/// File name of the Silero VAD model.
pub const VAD_FILE: &str = "silero_vad.onnx";
/// File name of the TinyLID language model (used by automatic language mode).
pub const LID_FILE: &str = "tinylid.bin";

/// Sample rate of the audio the recognizer accepts.
pub const SAMPLE_RATE: u32 = tinyasr::SAMPLE_RATE;

/// Peak amplitude below which a recording is near-silence: -40 dBFS.
pub const NEAR_SILENCE_PEAK: f32 = 0.01;

/// Speech the VAD must hear in automatic mode before the language is resolved: 1.5 s.
pub const AUTO_SPEECH_SAMPLES: usize = (SAMPLE_RATE as usize) * 3 / 2;

/// Shortest buffer worth handing to TinyLID: 0.1 s.
const MIN_LANGUAGE_AUDIO_SAMPLES: usize = (SAMPLE_RATE as usize) / 10;

/// The app recomputes partial text at most this often while recording.
pub const PARTIAL_MIN_INTERVAL_MS: u64 = 200;

/// Silero VAD: a chunk opens speech above `ON` and holds it above `OFF`.
const VAD_ON: f32 = 0.5;
const VAD_OFF: f32 = 0.35;
/// Speech shorter than this (a click, a cough) does not count as speech: 250 ms.
const MIN_SPEECH_SAMPLES: usize = (SAMPLE_RATE as usize) / 4;

/// Something went wrong loading the recognizer or running a dictation.
#[derive(Debug)]
pub enum RecognitionError {
    /// A required model file is missing from the model directory.
    MissingFile { path: PathBuf, what: &'static str },
    /// The recognition pack of this language is not installed.
    PackMissing(Language),
    /// A model file could not be read.
    ReadFile { path: PathBuf, source: std::io::Error },
    /// TinyASR rejected a model file or the pack does not hold the expected languages.
    ModelLoad(String),
    /// TinyASR rejected the session parameters.
    Session(String),
}

impl fmt::Display for RecognitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecognitionError::MissingFile { path, what } => {
                write!(f, "missing {what} model file: {}", path.display())
            }
            RecognitionError::PackMissing(language) => {
                write!(f, "language pack not installed: {} ({})", language.code(), language.pack())
            }
            RecognitionError::ReadFile { path, source } => {
                write!(f, "cannot read {}: {source}", path.display())
            }
            RecognitionError::ModelLoad(msg) => write!(f, "cannot load TinyASR models: {msg}"),
            RecognitionError::Session(msg) => write!(f, "cannot start a recognition session: {msg}"),
        }
    }
}

impl std::error::Error for RecognitionError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            RecognitionError::ReadFile { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// The recognizer: Silero VAD for gating, TinyLID when present, and the TinyASR packs
/// loaded so far (one per pack file, loaded on first use and reused afterwards).
///
/// Create once and reuse; every dictation gets its own session from [`Recognizer::start`].
pub struct Recognizer {
    models_dir: PathBuf,
    packs: Mutex<HashMap<&'static str, Arc<Models>>>,
    vad: Vad,
    lid: Option<lid::Model>,
}

impl Recognizer {
    /// Loads the models from `models_dir` (`silero_vad.onnx`, and `tinylid.bin` when present).
    ///
    /// TinyASR recognition packs are loaded lazily by [`Recognizer::start`], one per pack
    /// the chosen language belongs to. TinyLID is required only for automatic language mode;
    /// without it automatic mode falls back to Russian, as it does when TinyLID has no answer.
    pub fn load(models_dir: &Path) -> Result<Recognizer, RecognitionError> {
        let vad_path = models_dir.join(VAD_FILE);
        if !vad_path.is_file() {
            return Err(RecognitionError::MissingFile { path: vad_path, what: "VAD" });
        }

        let vad_bytes = std::fs::read(&vad_path)
            .map_err(|source| RecognitionError::ReadFile { path: vad_path.clone(), source })?;
        let vad = Vad::from_onnx(&vad_bytes).map_err(|e| RecognitionError::ModelLoad(e.to_owned()))?;

        let lid_path = models_dir.join(LID_FILE);
        let lid = if lid_path.is_file() {
            let bytes = std::fs::read(&lid_path)
                .map_err(|source| RecognitionError::ReadFile { path: lid_path.clone(), source })?;
            let mut lid = lid::Model::from_bytes(&bytes).map_err(|e| RecognitionError::ModelLoad(e.to_owned()))?;
            // Let TinyLID hear only the speech it is given.
            lid.set_vad(&vad_bytes).map_err(|e| RecognitionError::ModelLoad(e.to_owned()))?;
            Some(lid)
        } else {
            None
        };

        Ok(Recognizer {
            models_dir: models_dir.to_path_buf(),
            packs: Mutex::new(HashMap::new()),
            vad,
            lid,
        })
    }

    /// The TinyASR models of the pack that recognizes `language`.
    ///
    /// Loads the pack on first use and keeps it for later dictations until
    /// [`Recognizer::unload_pack`] drops it. A missing pack file yields
    /// [`RecognitionError::PackMissing`]; a pack that does not offer the language's code (or
    /// that TinyASR rejects) yields [`RecognitionError::ModelLoad`].
    fn models_for(&self, language: Language) -> Result<Arc<Models>, RecognitionError> {
        let pack = language.pack();
        if let Some(models) = self.packs.lock().expect("packs").get(pack) {
            return Ok(Arc::clone(models));
        }
        let pack_path = self.models_dir.join(pack);
        if !pack_path.is_file() {
            return Err(RecognitionError::PackMissing(language));
        }
        let vad_path = self.models_dir.join(VAD_FILE);
        let models = Models::load_file(&pack_path, &vad_path)
            .map_err(|e| RecognitionError::ModelLoad(format!("{pack}: {e}")))?;
        let langs = models.langs();
        if !langs.contains(&language.code()) {
            return Err(RecognitionError::ModelLoad(format!(
                "{pack} does not contain {}, found: {}",
                language.code(),
                langs.join(", ")
            )));
        }
        let models = Arc::new(models);
        self.packs
            .lock()
            .expect("packs")
            .insert(pack, Arc::clone(&models));
        Ok(models)
    }

    /// Drops the cached models of `pack` (when the pack file has been deleted): the memory is
    /// freed as soon as no running dictation holds them. Returns whether a cache entry was
    /// removed.
    pub fn unload_pack(&self, pack: &str) -> bool {
        self.packs.lock().expect("packs").remove(pack).is_some()
    }

    /// Starts one dictation in the given language mode.
    ///
    /// An explicit language opens a TinyASR session right away; automatic mode opens it
    /// once the VAD has heard enough speech for TinyLID to pick a single language.
    pub fn start(&self, mode: LanguageMode) -> Result<Dictation<'_>, RecognitionError> {
        Dictation::start(self, mode)
    }
}

/// What changed after pushing audio into a dictation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    /// The committed text so far (finalized words joined with spaces).
    pub committed: String,
    /// The current partial text, display-only; `None` when there are no pending words.
    pub partial: Option<String>,
    /// The language the session recognizes in; `None` in automatic mode until resolved.
    pub language: Option<Language>,
}

/// The result of a finished dictation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transcript {
    /// Committed text: finalized words joined with spaces, empty when none.
    pub text: String,
    /// The language the session recognized in, if one was chosen.
    pub language: Option<Language>,
}

enum State {
    /// Explicit language: audio streams straight into the session.
    Explicit { session: Session<'static> },
    /// Automatic mode before TinyLID resolved the language: audio is buffered.
    AutoBuffering { audio: Vec<f32> },
    /// Automatic mode after TinyLID resolved the language.
    AutoResolved { session: Session<'static>, language: Language },
    /// Finished or cancelled; the session is gone.
    Done,
}

/// One dictation. Created by [`Recognizer::start`]; drive it from one thread.
pub struct Dictation<'r> {
    rec: &'r Recognizer,
    /// The session borrows the models kept alive by `models` below. `state` is declared first
    /// so the session is always dropped before the last `Arc` clone of its models.
    state: State,
    tracker: VadTracker<'r>,
    peak: f32,
    committed_words: Vec<Word>,
    partial: Option<String>,
    /// The last non-empty partial text shown during the dictation; used as a fallback
    /// when a short utterance ends before any word is finalized.
    last_partial: Option<String>,
    /// The chosen language: the fixed mode's, or TinyLID's answer in automatic mode.
    resolved: Option<Language>,
    done: Option<Transcript>,
    /// Keeps the active pack's models alive for as long as `state` may borrow them.
    models: Option<Arc<Models>>,
}

/// A `'static` borrow of models kept alive by an `Arc` stored in the same [`Dictation`]
/// (declared after the session that borrows it, so it outlives the session).
fn models_ref(models: &Arc<Models>) -> &'static Models {
    // SAFETY: `models` is an `Arc<Models>`; the pointer stays valid while any clone of the
    // `Arc` exists, and `Dictation::models` holds one until after `Dictation::state` (which
    // owns the `Session` borrowing it) is dropped.
    unsafe { &*(Arc::as_ptr(models) as *const Models) }
}

impl<'r> Dictation<'r> {
    fn start(rec: &'r Recognizer, mode: LanguageMode) -> Result<Dictation<'r>, RecognitionError> {
        let mut models = None;
        let (state, resolved) = match mode {
            LanguageMode::Fixed(language) => {
                let loaded = rec.models_for(language)?;
                let session = Session::new(models_ref(&loaded), language.code(), Options::default())
                    .map_err(RecognitionError::Session)?;
                models = Some(loaded);
                (State::Explicit { session }, Some(language))
            }
            LanguageMode::Auto => (State::AutoBuffering { audio: Vec::new() }, None),
        };
        Ok(Dictation {
            rec,
            state,
            tracker: VadTracker::new(&rec.vad),
            peak: 0.0,
            committed_words: Vec::new(),
            partial: None,
            last_partial: None,
            resolved,
            done: None,
            models,
        })
    }

    /// Feeds 16 kHz mono float audio in [-1, 1].
    ///
    /// In automatic mode the audio is buffered until the VAD has heard 1.5 s of speech (or
    /// until [`Dictation::finish`] if the utterance is shorter); the language is then
    /// resolved and the buffered audio is fed to the session first, so the start of the
    /// utterance is kept.
    pub fn push(&mut self, audio: &[f32]) -> Result<Update, RecognitionError> {
        if self.done.is_some() {
            return Ok(self.update());
        }

        for &sample in audio {
            self.peak = self.peak.max(sample.abs());
        }
        self.tracker.process(audio);

        let auto_ready = match &mut self.state {
            State::Explicit { session } => {
                let events = session.push(audio);
                apply_events(events, &mut self.committed_words, &mut self.partial);
                false
            }
            State::AutoBuffering { audio: buffered } => {
                buffered.extend_from_slice(audio);
                self.tracker.speech_samples() >= AUTO_SPEECH_SAMPLES
            }
            State::AutoResolved { session, .. } => {
                let events = session.push(audio);
                apply_events(events, &mut self.committed_words, &mut self.partial);
                false
            }
            State::Done => false,
        };
        if auto_ready {
            self.resolve_auto()?;
        }
        if let Some(partial) = self.partial.as_deref().filter(|p| !p.trim().is_empty()) {
            self.last_partial = Some(partial.to_owned());
        }
        Ok(self.update())
    }

    /// Ends the audio and returns the committed transcript.
    ///
    /// Audio with no VAD speech, or whose peak is below -40 dBFS (near-silence), commits
    /// empty text. In automatic mode an utterance shorter than the 1.5 s mark is resolved
    /// here from the buffered audio. When a short utterance ends before TinyASR finalizes
    /// any word, the last partial text shown during the dictation is returned instead, so
    /// the words the user saw are not lost. Partial text is cleared.
    pub fn finish(&mut self) -> Result<Transcript, RecognitionError> {
        if let Some(transcript) = &self.done {
            return Ok(transcript.clone());
        }

        let silent = !self.tracker.any_speech() || self.peak < NEAR_SILENCE_PEAK;
        let state = std::mem::replace(&mut self.state, State::Done);
        let transcript = match state {
            State::Explicit { mut session } => {
                let text = if silent {
                    self.committed_words.clear();
                    String::new()
                } else {
                    let events = session.finish();
                    apply_events(events, &mut self.committed_words, &mut self.partial);
                    join_words(&self.committed_words)
                };
                Transcript { text: self.text_or_partial(text), language: self.resolved }
            }
            State::AutoBuffering { audio } => {
                if silent {
                    self.committed_words.clear();
                    Transcript { text: String::new(), language: None }
                } else {
                    let language = self.detect_language(&audio);
                    let loaded = self.rec.models_for(language)?;
                    let mut session = Session::new(models_ref(&loaded), language.code(), Options::default())
                        .map_err(RecognitionError::Session)?;
                    self.models = Some(loaded);
                    let mut events = session.push(&audio);
                    events.extend(session.finish());
                    apply_events(events, &mut self.committed_words, &mut self.partial);
                    self.resolved = Some(language);
                    let text = join_words(&self.committed_words);
                    Transcript { text: self.text_or_partial(text), language: Some(language) }
                }
            }
            State::AutoResolved { mut session, language } => {
                let text = if silent {
                    self.committed_words.clear();
                    String::new()
                } else {
                    let events = session.finish();
                    apply_events(events, &mut self.committed_words, &mut self.partial);
                    join_words(&self.committed_words)
                };
                Transcript { text: self.text_or_partial(text), language: Some(language) }
            }
            State::Done => Transcript { text: self.committed(), language: self.resolved },
        };

        self.partial = None;
        self.done = Some(transcript.clone());
        Ok(transcript)
    }

    /// The finalized text, or the last partial shown when the final decode came back empty
    /// (TinyASR drops the open words of a short utterance whose re-decode goes blank).
    fn text_or_partial(&self, text: String) -> String {
        if !text.trim().is_empty() {
            return text;
        }
        match &self.last_partial {
            Some(partial) => partial_text(partial).unwrap_or_default(),
            None => text,
        }
    }

    /// Discards the dictation: the session is dropped, nothing is committed, and partial
    /// text is cleared. [`Dictation::finish`] afterwards returns an empty transcript.
    pub fn cancel(&mut self) {
        self.state = State::Done;
        self.committed_words.clear();
        self.partial = None;
        self.done = Some(Transcript { text: String::new(), language: self.resolved });
    }

    /// The current partial text (display-only); cleared on commit, finish, or cancel.
    pub fn partial(&self) -> Option<&str> {
        self.partial.as_deref()
    }

    /// The committed text so far.
    pub fn committed(&self) -> String {
        join_words(&self.committed_words)
    }

    /// The language the session recognizes in; `None` in automatic mode until resolved.
    pub fn language(&self) -> Option<Language> {
        self.resolved
    }

    fn update(&self) -> Update {
        Update { committed: self.committed(), partial: self.partial.clone(), language: self.resolved }
    }

    /// Resolves the language from the buffered audio and feeds the buffer to the new
    /// session as its first audio.
    fn resolve_auto(&mut self) -> Result<(), RecognitionError> {
        let State::AutoBuffering { audio } = std::mem::replace(&mut self.state, State::Done) else {
            return Ok(());
        };
        let language = self.detect_language(&audio);
        let loaded = self.rec.models_for(language)?;
        let mut session = Session::new(models_ref(&loaded), language.code(), Options::default())
            .map_err(RecognitionError::Session)?;
        let events = session.push(&audio);
        apply_events(events, &mut self.committed_words, &mut self.partial);
        self.models = Some(loaded);
        self.resolved = Some(language);
        self.state = State::AutoResolved { session, language };
        Ok(())
    }

    fn detect_language(&self, audio: &[f32]) -> Language {
        let detected = match &self.rec.lid {
            Some(lid) if audio.len() >= MIN_LANGUAGE_AUDIO_SAMPLES => {
                lid.detect(audio, Language::CODES)
            }
            _ => None,
        };
        match detected {
            Some((code, p)) => resolve_auto_language(Some((code.as_str(), p))),
            None => resolve_auto_language(None),
        }
    }
}

/// Tracks Silero VAD over the pushed audio: speech time for automatic language mode and
/// whether any real speech was heard at all.
struct VadTracker<'r> {
    vad: &'r Vad,
    state: VadState,
    pending: Vec<f32>,
    on: bool,
    run: usize,
    speech_samples: usize,
    speech: bool,
}

impl<'r> VadTracker<'r> {
    fn new(vad: &'r Vad) -> VadTracker<'r> {
        VadTracker {
            vad,
            state: VadState::new(),
            pending: Vec::new(),
            on: false,
            run: 0,
            speech_samples: 0,
            speech: false,
        }
    }

    fn process(&mut self, audio: &[f32]) {
        const CHUNK: usize = 512;
        self.pending.extend_from_slice(audio);
        let whole = self.pending.len() / CHUNK * CHUNK;
        let (chunks, _) = self.pending[..whole].as_chunks::<CHUNK>();
        for chunk in chunks {
            let p = self.vad.chunk(&mut self.state, chunk);
            self.on = p > VAD_ON || (self.on && p > VAD_OFF);
            if self.on {
                self.speech_samples += CHUNK;
                self.run += CHUNK;
                if self.run >= MIN_SPEECH_SAMPLES {
                    self.speech = true;
                }
            } else {
                self.run = 0;
            }
        }
        self.pending.drain(..whole);
    }

    /// Samples the VAD has heard as speech (hysteresis kept).
    fn speech_samples(&self) -> usize {
        self.speech_samples
    }

    /// Whether any speech run of at least 250 ms was heard.
    fn any_speech(&self) -> bool {
        self.speech
    }
}

/// Applies TinyASR events to the running committed words and partial text.
fn apply_events(events: Vec<Event>, committed_words: &mut Vec<Word>, partial: &mut Option<String>) {
    for event in events {
        match event {
            Event::Commit(words) => {
                committed_words.extend(words);
                // Finalized words are no longer partial.
                *partial = None;
            }
            Event::Replace(words) => {
                // Only emitted when the paragraph model is loaded, which Sotto does not load.
                *committed_words = words;
                *partial = None;
            }
            Event::Partial { open, tail } => {
                let words: Vec<Word> = open.into_iter().chain(tail).collect();
                let text = join_words(&words);
                *partial = (!text.is_empty()).then_some(text);
            }
            Event::Eou { .. } => {}
        }
    }
}

/// Joins recognized words the way TinyASR does: a space between words unless the word
/// carries `join`, newline pseudo-words dropped.
fn join_words(words: &[Word]) -> String {
    let mut out = String::new();
    for (i, word) in words.iter().enumerate() {
        if word.text == "\n" || word.text == "\n\n" {
            continue;
        }
        if i > 0 && !word.join && !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&word.text);
    }
    out
}

/// A partial text usable as a final transcript: trimmed, and without the "…" marker
/// TinyASR puts on an unfinished last word.
fn partial_text(partial: &str) -> Option<String> {
    let trimmed = partial.trim();
    let stripped = trimmed
        .strip_suffix("...")
        .or_else(|| trimmed.strip_suffix("…"))
        .unwrap_or(trimmed)
        .trim_end();
    (!stripped.is_empty()).then(|| stripped.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, join: bool) -> Word {
        Word { text: text.to_owned(), start: 0.0, end: 0.0, join }
    }

    #[test]
    fn words_join_with_spaces_unless_flagged() {
        let words = [word("A", false), word("rolling", false), word("stone", false), word(".", true)];
        assert_eq!(join_words(&words), "A rolling stone.");
    }

    #[test]
    fn newline_pseudo_words_are_dropped() {
        let words = [word("first", false), word("\n", false), word("second", false), word("\n\n", false)];
        assert_eq!(join_words(&words), "first second");
    }

    #[test]
    fn no_words_is_empty_text() {
        assert_eq!(join_words(&[]), "");
    }

    #[test]
    fn partial_text_drops_the_unfinished_word_marker() {
        assert_eq!(partial_text("Наше время...").as_deref(), Some("Наше время"));
        assert_eq!(partial_text("Наше время…").as_deref(), Some("Наше время"));
        assert_eq!(partial_text("  При  ").as_deref(), Some("При"));
        assert_eq!(partial_text("..."), None);
        assert_eq!(partial_text("   "), None);
    }
}
