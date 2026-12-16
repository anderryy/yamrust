use super::{Scope, MIX_RATE};
use rustfft::{num_complex::Complex32, Fft, FftPlanner};
use std::f32::consts::TAU;
use std::sync::Arc;

pub(super) const FFT_LEN: usize = 4096;
const POINTS: usize = 192;
const LOW_HZ: f32 = 32.;
const HIGH_HZ: f32 = 18000.;
const RANGE_DB: f32 = 78.;

const FL_POINTS: usize = 274;
const FL_RANGE_DB: f32 = 80.;
type Band = Vec<(usize, f32)>;

#[derive(Clone, Copy)]
pub(super) enum Scale {
    Classic,
    Fl,
}

// The reference panel uses nearly linear spacing for bass, then about
// 32 columns per octave. Roll off the last octave gently near 19 kHz.
fn fl_band(i: usize) -> Band {
    let x = i as f32;
    let hz = if x < 52. {
        x * 190. / 52.
    } else {
        190. * (0.02145 * (x - 52.) - 0.00355 * (x - 232.).max(0.)).exp()
    };
    if hz < 10. {
        return Vec::new();
    }
    let center = hz * FFT_LEN as f32 / MIX_RATE as f32;
    let mut weights = triangle(center, (center * 0.036).max(1.));
    // Apply the measured display curve to band energy, never to the audio.
    // Normalize the kernel so narrow low-frequency bands do not gain energy
    // when several displayed points fall inside a single FFT bin.
    let tilt_db = (1.55 * (hz / 1000.).log2()).min(4.5)
        - 30. * (46. / hz).log2().max(0.)
        - 6. * (hz / 14000.).log2().max(0.);
    let total: f32 = weights.iter().map(|(_, w)| w).sum();
    let gain = 0.02145 * center * 10_f32.powf(tilt_db / 10.) / total;
    for (_, weight) in &mut weights {
        *weight *= gain;
    }
    weights
}

fn triangle(center: f32, radius: f32) -> Band {
    let first = ((center - radius).ceil() as usize).max(1);
    let last = ((center + radius).floor() as usize).min(FFT_LEN / 2);
    (first..=last)
        .map(|k| (k, (1. - (k as f32 - center).abs() / radius).max(0.)))
        .collect()
}

// Owned by the UI thread. The audio callback only writes PCM into Scope.
pub(super) struct Spectrum {
    fft: Arc<dyn Fft<f32>>,
    buffer: Vec<Complex32>,
    scratch: Vec<Complex32>,
    window: Vec<f32>,
    bands: Vec<Band>,
    fl_bands: Vec<Band>,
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
                let mut weights = triangle(center, radius);
                // Pink noise has power proportional to 1/k. Give every band
                // the same response, even where an FFT bin spans several bands.
                let pink: f32 = weights.iter().map(|(k, w)| w / *k as f32).sum();
                let gain = (ratio - 1.) / pink;
                for (_, w) in &mut weights {
                    *w *= gain;
                }
                weights
            })
            .collect();
        Self {
            scratch: vec![Complex32::default(); fft.get_inplace_scratch_len()],
            fft,
            buffer: vec![Complex32::default(); FFT_LEN],
            window,
            bands,
            fl_bands: (0..FL_POINTS).map(fl_band).collect(),
        }
    }

    pub(super) fn analyze(&mut self, scope: &Scope, scale: Scale) -> Vec<i16> {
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
        let (bands, range) = match scale {
            Scale::Classic => (&self.bands, RANGE_DB),
            Scale::Fl => (&self.fl_bands, FL_RANGE_DB),
        };
        bands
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
                let level = 1. + 10. * power.max(1e-12).log10() / range;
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
    fn fl_peak_positions_match_the_reference_panel() {
        let scope = Scope::new();
        let mut spectrum = Spectrum::new();
        for (hz, column) in [
            (55., 15),
            (190., 52),
            (1000., 129),
            (4000., 194),
            (10000., 237),
        ] {
            tone(&scope, hz, 0.2);
            let data = spectrum.analyze(&scope, Scale::Fl);
            let peak = data.iter().enumerate().max_by_key(|(_, v)| *v).unwrap().0;
            assert_eq!(data.len(), FL_POINTS);
            assert!(peak.abs_diff(column) <= 3, "{hz} Hz peaked at {peak}");
            assert!(data[peak] > 16000);
        }
    }

    #[test]
    fn fl_is_silent_on_mute_and_keeps_classic_intact() {
        let scope = Scope::new();
        let mut spectrum = Spectrum::new();
        tone(&scope, 220., 0.2);
        let classic = spectrum.analyze(&scope, Scale::Classic);
        assert!(spectrum.analyze(&scope, Scale::Fl).iter().any(|&v| v > 0));
        assert_eq!(spectrum.analyze(&scope, Scale::Classic), classic);
        tone(&scope, 220., 0.);
        assert!(spectrum.analyze(&scope, Scale::Fl).iter().all(|&v| v == 0));
    }

    #[test]
    fn pink_noise_power_is_flat_within_a_tenth_of_a_db() {
        let spectrum = Spectrum::new();
        let levels: Vec<f32> = spectrum
            .bands
            .iter()
            .map(|band| {
                let power: f32 = band.iter().map(|(bin, weight)| weight / *bin as f32).sum();
                10. * power.log10()
            })
            .collect();
        assert!(levels
            .iter()
            .all(|v| v.is_finite() && (v - levels[0]).abs() < 0.1));
    }

    #[test]
    fn stereo_peaks_follow_log_frequency_across_ring_wrap() {
        let scope = Scope::new();
        let mut spectrum = Spectrum::new();
        for hz in [80., 1000., 10000.] {
            tone(&scope, hz, 0.6);
            let data = spectrum.analyze(&scope, Scale::Classic);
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
            spectrum
                .analyze(&scope, Scale::Classic)
                .into_iter()
                .max()
                .unwrap()
        };
        let delta_db = (peak(0.5) - peak(0.05)) as f32 * RANGE_DB / i16::MAX as f32;
        assert!((delta_db - 20.).abs() < 0.1);
        assert_eq!(peak(0.), 0);
    }
}
