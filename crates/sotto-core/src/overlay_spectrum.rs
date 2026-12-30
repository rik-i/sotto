const BAND_COUNT: usize = 5;
const FFT_SIZE: usize = 256;

/// Smoothed five-band spectrum levels in `0.0..=1.0`.
#[derive(Clone, Debug, Default)]
pub struct SpectrumSmoother {
    levels: [f32; BAND_COUNT],
}

impl SpectrumSmoother {
    pub fn push_samples(&mut self, mono_16k: &[f32]) -> [f32; BAND_COUNT] {
        let raw = band_energy(mono_16k);
        for (level, sample) in self.levels.iter_mut().zip(raw) {
            let target = sample.clamp(0.0, 1.0);
            if target > *level {
                *level = *level * 0.35 + target * 0.65;
            } else {
                *level = *level * 0.75 + target * 0.25;
            }
        }
        self.levels
    }

    pub fn levels(&self) -> [f32; BAND_COUNT] {
        self.levels
    }

    pub fn collapse_to_processing(&mut self) {
        for level in &mut self.levels {
            *level *= 0.35;
        }
    }
}

#[allow(clippy::needless_range_loop)]
fn band_energy(samples: &[f32]) -> [f32; BAND_COUNT] {
    if samples.is_empty() {
        return [0.0; BAND_COUNT];
    }
    let mut window = [0.0f32; FFT_SIZE];
    let take = samples.len().min(FFT_SIZE);
    window[..take].copy_from_slice(&samples[samples.len() - take..]);
    let mut magnitudes = vec![0.0f32; FFT_SIZE / 2];
    for k in 1..magnitudes.len() {
        let mut re = 0.0f32;
        let mut im = 0.0f32;
        for (n, sample) in window.iter().enumerate() {
            let angle = 2.0 * std::f32::consts::PI * k as f32 * n as f32 / FFT_SIZE as f32;
            re += sample * angle.cos();
            im += sample * angle.sin();
        }
        magnitudes[k] = (re * re + im * im).sqrt() / FFT_SIZE as f32;
    }
    let bands = [
        (1, 3),
        (3, 6),
        (6, 12),
        (12, 24),
        (24, magnitudes.len()),
    ];
    let mut out = [0.0f32; BAND_COUNT];
    for (idx, (start, end)) in bands.into_iter().enumerate() {
        let sum: f32 = magnitudes[start..end.min(magnitudes.len())].iter().sum();
        let len = (end - start).max(1) as f32;
        out[idx] = (sum / len) * 8.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_yields_near_zero_bands() {
        let mut s = SpectrumSmoother::default();
        let levels = s.push_samples(&[0.0; 512]);
        assert!(levels.iter().all(|l| *l < 0.05));
    }
}