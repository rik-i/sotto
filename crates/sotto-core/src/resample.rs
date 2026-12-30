//! Downmix and resample captured audio to 16 kHz mono for the recognition session.

use crate::recognition::SAMPLE_RATE;

/// Averages interleaved PCM samples into mono.
pub fn downmix_interleaved(interleaved: &[f32], channels: usize) -> Vec<f32> {
    assert!(channels >= 1);
    if channels == 1 {
        return interleaved.to_vec();
    }
    let frames = interleaved.len() / channels;
    let mut mono = Vec::with_capacity(frames);
    for frame in 0..frames {
        let base = frame * channels;
        let sum: f32 = interleaved[base..base + channels].iter().sum();
        mono.push(sum / channels as f32);
    }
    mono
}

/// Resamples mono `input` at `from_rate` Hz to [`SAMPLE_RATE`] with linear interpolation.
pub fn resample_mono(input: &[f32], from_rate: u32) -> Vec<f32> {
    if from_rate == 0 {
        return Vec::new();
    }
    if from_rate == SAMPLE_RATE {
        return input.to_vec();
    }
    if input.is_empty() {
        return Vec::new();
    }
    let out_len = ((input.len() as u64).saturating_mul(SAMPLE_RATE as u64) / from_rate as u64) as usize;
    let mut out = Vec::with_capacity(out_len.max(1));
    for i in 0..out_len {
        let src_pos = i as f64 * from_rate as f64 / SAMPLE_RATE as f64;
        let idx = src_pos.floor() as usize;
        let frac = (src_pos - idx as f64) as f32;
        let a = input.get(idx).copied().unwrap_or(0.0);
        let b = input.get(idx + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

/// Downmixes when needed and resamples to session rate.
pub fn capture_to_session_rate(interleaved: &[f32], channels: u16, sample_rate: u32) -> Vec<f32> {
    let mono = downmix_interleaved(interleaved, channels.max(1) as usize);
    resample_mono(&mono, sample_rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampled_length_matches_source_duration() {
        let from_rate = 44_100u32;
        let seconds = 2.0;
        let len = (from_rate as f64 * seconds).round() as usize;
        let input: Vec<f32> = (0..len).map(|i| (i as f32 * 0.001).sin()).collect();
        let out = resample_mono(&input, from_rate);
        let expected = (SAMPLE_RATE as f64 * seconds).round() as usize;
        let delta = (out.len() as i64 - expected as i64).unsigned_abs();
        assert!(delta <= 2, "got {} expected ~{expected}", out.len());
    }
}