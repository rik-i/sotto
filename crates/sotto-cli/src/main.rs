//! `sotto-dictate` — the dev entry point for the recognition seam: an audio file plus a
//! language in, the committed transcript out. No microphone, no UI.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use sotto_core::recognition::SAMPLE_RATE;
use sotto_core::wav::read_wav_file;
use sotto_core::{LanguageMode, Recognizer, paths};

const USAGE: &str = "\
usage: sotto-dictate <audio.wav> [--lang ru|en|uk|auto] [--models <dir>] [--verbose]

  <audio.wav>      mono 16-bit PCM WAV at 16 kHz
  --lang           recognition language (default: ru)
  --models         directory with en-ru-uk.tzf and silero_vad.onnx
                   (default: $SOTTO_MODEL_DIR, else the app data models directory)
  --verbose        print committed/partial updates to stderr
  -h, --help       show this help";

/// Audio is pushed to the session in 100 ms chunks, as the capture path does.
const PUSH_CHUNK: usize = SAMPLE_RATE as usize / 10;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("sotto-dictate: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut audio_path: Option<PathBuf> = None;
    let mut lang = LanguageMode::DEFAULT;
    let mut models_dir: Option<PathBuf> = None;
    let mut verbose = false;

    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let arg = arg.to_string_lossy().into_owned();
        match arg.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--verbose" | "-v" => verbose = true,
            "--lang" | "-l" => {
                let value = next_arg(&mut args, "--lang")?;
                lang = LanguageMode::parse(&value).map_err(|e| e.to_string())?;
            }
            "--models" | "-m" => {
                let value = next_arg(&mut args, "--models")?;
                models_dir = Some(PathBuf::from(value));
            }
            other if other.starts_with('-') => return Err(format!("unknown option {other}\n{USAGE}")),
            _ => {
                if audio_path.replace(PathBuf::from(arg)).is_some() {
                    return Err(format!("only one audio file is accepted\n{USAGE}"));
                }
            }
        }
    }

    let audio_path = audio_path.ok_or_else(|| format!("no audio file given\n{USAGE}"))?;
    let models_dir = models_dir
        .or_else(|| std::env::var_os("SOTTO_MODEL_DIR").map(PathBuf::from))
        .or_else(paths::models_dir)
        .ok_or("cannot determine the app data directory; pass --models <dir>")?;

    let wav = read_wav_file(&audio_path).map_err(|e| format!("{}: {e}", audio_path.display()))?;
    if wav.sample_rate != SAMPLE_RATE {
        return Err(format!(
            "{}: {} Hz audio, expected {SAMPLE_RATE} Hz (the dev CLI takes 16 kHz audio)",
            audio_path.display(),
            wav.sample_rate
        ));
    }

    let recognizer = Recognizer::load(&models_dir).map_err(|e| e.to_string())?;
    let mut dictation = recognizer.start(lang).map_err(|e| e.to_string())?;

    for chunk in wav.samples.chunks(PUSH_CHUNK) {
        let update = dictation.push(chunk).map_err(|e| e.to_string())?;
        if verbose {
            eprintln!(
                "committed: {:?}  partial: {:?}  language: {:?}",
                update.committed,
                update.partial,
                update.language.map(|l| l.code())
            );
        }
    }

    let transcript = dictation.finish().map_err(|e| e.to_string())?;
    if verbose {
        eprintln!("language: {:?}", transcript.language.map(|l| l.code()));
    }

    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    writeln!(out, "{}", transcript.text).map_err(|e| e.to_string())?;
    Ok(())
}

fn next_arg(args: &mut impl Iterator<Item = std::ffi::OsString>, flag: &str) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("{flag} needs a value"))?
        .into_string()
        .map_err(|_| format!("{flag} value is not valid UTF-8"))
}
