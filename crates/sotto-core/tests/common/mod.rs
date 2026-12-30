//! Shared helpers for the fixture tests.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::OnceLock;

use sotto_core::{Recognizer, paths};

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

pub fn fixtures_dir() -> PathBuf {
    repo_root().join("fixtures")
}

/// The models directory: `$SOTTO_MODEL_DIR` when set, else the app data models directory.
pub fn model_dir() -> PathBuf {
    let dir = std::env::var_os("SOTTO_MODEL_DIR")
        .map(PathBuf::from)
        .or_else(paths::models_dir)
        .expect("cannot determine the models directory; set SOTTO_MODEL_DIR");
    assert!(
        dir.join(sotto_core::recognition::ASR_FILE).is_file(),
        "TinyASR models not found in {}; set SOTTO_MODEL_DIR to the model directory",
        dir.display()
    );
    dir
}

/// One recognizer for the whole test binary, loaded once from the models directory.
pub fn recognizer() -> &'static Recognizer {
    static RECOGNIZER: OnceLock<Recognizer> = OnceLock::new();
    RECOGNIZER.get_or_init(|| Recognizer::load(&model_dir()).expect("recognizer loads"))
}

pub fn expected() -> serde_json::Value {
    let text = std::fs::read_to_string(fixtures_dir().join("expected.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// The expected normalized form from `fixtures/expected.json`.
pub fn expected_normalized(key: &str) -> String {
    expected()[key]["normalized"].as_str().unwrap().to_owned()
}

/// Lowercase, punctuation stripped, whitespace collapsed.
pub fn normalize(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads a fixture WAV as mono float samples.
pub fn read_fixture(file: &str) -> Vec<f32> {
    let wav = sotto_core::wav::read_wav_file(&fixtures_dir().join(file)).unwrap();
    assert_eq!(wav.sample_rate, 16000, "{file} must be 16 kHz");
    wav.samples
}
