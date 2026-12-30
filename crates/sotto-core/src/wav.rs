//! A minimal WAV reader for the test fixtures and the dev CLI.
//!
//! Supports mono 16-bit PCM WAV. The capture path (downmix, resample) lives elsewhere.

use std::fmt;
use std::path::Path;

/// A decoded mono audio buffer.
#[derive(Clone, Debug, PartialEq)]
pub struct Wav {
    pub sample_rate: u32,
    /// Mono samples in [-1, 1).
    pub samples: Vec<f32>,
}

/// The file is not a WAV this reader understands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WavError {
    NotWav,
    MissingChunk(&'static str),
    /// Only mono 16-bit PCM is supported; carries a description of what was found.
    Unsupported(String),
    Truncated,
}

impl fmt::Display for WavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WavError::NotWav => f.write_str("not a RIFF/WAVE file"),
            WavError::MissingChunk(name) => write!(f, "WAV file has no {name} chunk"),
            WavError::Unsupported(found) => write!(f, "unsupported WAV format: {found}"),
            WavError::Truncated => f.write_str("WAV file is truncated"),
        }
    }
}

impl std::error::Error for WavError {}

/// Reads a mono 16-bit PCM WAV file.
pub fn read_wav_file(path: &Path) -> Result<Wav, WavError> {
    let bytes = std::fs::read(path).map_err(|_| WavError::Truncated)?;
    read_wav(&bytes)
}

/// Decodes mono 16-bit PCM WAV bytes.
pub fn read_wav(bytes: &[u8]) -> Result<Wav, WavError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(WavError::NotWav);
    }

    let mut format: Option<(u16, u16, u32, u16)> = None; // (format, channels, sample_rate, bits)
    let mut data: Option<&[u8]> = None;

    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        let body_start = at + 8;
        let body_end = body_start.checked_add(size).filter(|&e| e <= bytes.len()).ok_or(WavError::Truncated)?;
        let body = &bytes[body_start..body_end];
        match id {
            b"fmt " => {
                if body.len() < 16 {
                    return Err(WavError::Truncated);
                }
                let format_tag = u16::from_le_bytes([body[0], body[1]]);
                let channels = u16::from_le_bytes([body[2], body[3]]);
                let sample_rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
                let bits = u16::from_le_bytes([body[14], body[15]]);
                format = Some((format_tag, channels, sample_rate, bits));
            }
            b"data" => data = Some(body),
            _ => {}
        }
        // Chunks are word-aligned: an odd size is followed by one pad byte.
        at = body_end + (size & 1);
    }

    let (format_tag, channels, sample_rate, bits) = format.ok_or(WavError::MissingChunk("fmt "))?;
    if format_tag != 1 {
        return Err(WavError::Unsupported(format!("format tag {format_tag}, expected PCM (1)")));
    }
    if channels != 1 {
        return Err(WavError::Unsupported(format!("{channels} channels, expected mono")));
    }
    if bits != 16 {
        return Err(WavError::Unsupported(format!("{bits}-bit samples, expected 16-bit")));
    }

    let data = data.ok_or(WavError::MissingChunk("data"))?;
    let (frames, _) = data.as_chunks::<2>();
    let samples = frames
        .iter()
        .map(|b| f32::from(i16::from_le_bytes(*b)) / 32768.0)
        .collect();

    Ok(Wav { sample_rate, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_bytes(channels: u16, bits: u16, rate: u32, pcm: &[i16]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&((pcm.len() * 2) as u32).to_le_bytes());
        for s in pcm {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn decodes_mono_16_bit_pcm() {
        let bytes = wav_bytes(1, 16, 16000, &[0, 16384, -16384, i16::MIN]);
        let wav = read_wav(&bytes).unwrap();
        assert_eq!(wav.sample_rate, 16000);
        assert_eq!(wav.samples, vec![0.0, 0.5, -0.5, -1.0]);
    }

    #[test]
    fn rejects_non_wav_and_unsupported_formats() {
        assert_eq!(read_wav(b"not a wav file at all"), Err(WavError::NotWav));
        assert!(matches!(read_wav(&wav_bytes(2, 16, 16000, &[0, 0])), Err(WavError::Unsupported(_))));
        assert!(matches!(read_wav(&wav_bytes(1, 8, 16000, &[0])), Err(WavError::Unsupported(_))));
    }

    #[test]
    fn truncated_data_is_an_error() {
        let mut bytes = wav_bytes(1, 16, 16000, &[0, 1, 2]);
        bytes.truncate(bytes.len() - 2);
        assert_eq!(read_wav(&bytes), Err(WavError::Truncated));
    }
}
