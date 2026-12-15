use super::{Scope, MIX_RATE};
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::f32::consts::TAU;
use std::sync::Arc;

pub(super) const FFT_LEN: usize = 4096;
const POINTS: usize = 192;
const LOW_HZ: f32 = 32.;
const HIGH_HZ: f32 = 18000.;
const RANGE_DB: f32 = 78.;

// Owned by the UI thread. The audio callback only writes PCM into Scope.
pub(super) struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    buffer: Vec<Complex32>,
    scratch: Vec<Complex32>,
    window: Vec<f32>,
    bands: Vec<Vec<(usize, f32)>>,
}

impl Spectrum {
    pub(super) fn new() -> Self {
        let fft = FftPlanner::new().plan_fft_forward(FFT_LEN);
        let n = FFT_LEN as f32;
        // Hann window, including PCM scaling and coherent gain correction.
        let window = (0..FFT_LEN)
            .map(|i| (1. - (TAU * i as f32 / n).cos()) / (32767. * n))
            .collect();
        let ratio = (HIGH_HZ / LOW_HZ).powf(1. / (POINTS - 1) as f32);
        let bands = (0..POINTS)
            .map(|i| {
                let center = LOW_HZ * ratio.powi(i as i32) * n / MIX_RATE as f32;
                // Interpolate adjacent bins in the bass and integrate power
                // over progressively wider triangular bands in the treble.
                let radius = (center * (ratio - 1.)).max(1.);
                let first = ((center - radius).ceil() as usize).max(1);
                let last = ((center + radius).floor() as usize).min(FFT_LEN / 2);
                (first..=last)
                    .map(|k| (k, (1. - (k as f32 - center).abs() / radius).max(0.)))
                    .collect()
            })
            .collect();
        Self {
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            fft,
            buffer: vec![Complex32::default(); FFT_LEN],
            window,
            bands,
        }
    }

    pub(super) fn analyze(&mut self, scope: &Scope) -> Vec<i16> {
        for ((z, gain), (l, r)) in self
            .buffer
            .iter_mut()
            .zip(&self.window)
            .zip(scope.recent(FFT_LEN))
        {
            *z = Complex32::new(l as f32 * gain, r as f32 * gain);
        }
        self.fft
            .process_with_scratch(&mut self.buffer, &mut self.scratch);
        self.bands
            .iter()
            .map(|band| {
                // L + iR encodes both channels in one FFT. Adding powers at
                // opposite frequencies cancels the cross terms, even for L = -R.
                let power: f32 = band
                    .iter()
                    .map(|&(k, weight)| {
                        weight * (self.buffer[k].norm_sqr() + self.buffer[FFT_LEN - k].norm_sqr())
                    })
                    .sum();
                let level = 1. + 10. * power.max(1e-12).log10() / RANGE_DB;
                (level.clamp(0., 1.) * i16::MAX as f32).round() as i16
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(scope: &Scope, hz: f32, gain: f32) {
        for i in 0..FFT_LEN {
            let v = gain * (TAU * hz * i as f32 / MIX_RATE as f32).sin();
            scope.push(v, -v);
        }
    }

    #[test]
    fn stereo_peaks_follow_log_frequency_across_ring_wrap() {
        let scope = Scope::new();
        let mut spectrum = Spectrum::new();
        for hz in [80., 1000., 10000.] {
            tone(&scope, hz, 0.6);
            let data = spectrum.analyze(&scope);
            let (index, level) = data.iter().enumerate().max_by_key(|(_, v)| *v).unwrap();
            let expected = (hz / LOW_HZ).ln() / (HIGH_HZ / LOW_HZ).ln() * (POINTS - 1) as f32;
            assert!(
                (index as f32 - expected).abs() < 3.,
                "{hz} Hz peaked at {index}"
            );
            assert!(*level > 26000);
        }
    }

    #[test]
    fn spectrum_tracks_gain_and_silence_without_normalizing_each_frame() {
        let scope = Scope::new();
        let mut spectrum = Spectrum::new();
        let mut peak = |gain| {
            tone(&scope, 1500., gain);
            spectrum.analyze(&scope).into_iter().max().unwrap()
        };
        let delta_db = (peak(0.5) - peak(0.05)) as f32 * RANGE_DB / i16::MAX as f32;
        assert!((delta_db - 20.).abs() < 0.1);
        assert_eq!(peak(0.), 0);
    }
}
