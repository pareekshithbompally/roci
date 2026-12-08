//! The voice band meter: how loud the low, middle and high voice bands are in 16 kHz mono audio, on the old app's
//! analyser scale (a Web Audio `AnalyserNode`: Blackman window, spectrum scaled by 1/N, the band's bin powers summed,
//! then the loudness of their square root). A full-scale sine reads about −11.2 dB in its band. The dictation sends it
//! about 60 times a second; the app's field draws from it, and its noise floor is the app's.

use std::ops::RangeInclusive;
use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};

use super::audio::SAMPLE_RATE;

/// The voice bands, Hz: the voice's body, its vowels, and its consonants (the old app's ribbons).
const BAND_EDGES: [(f32, f32); 3] = [(80.0, 350.0), (350.0, 2200.0), (2200.0, 7500.0)];
/// The most recent samples one reading looks at: the old analyser's `fftSize`.
pub(crate) const WINDOW_SAMPLES: usize = 2048;
/// What silence reads (the log of nothing): the old app's own minimum, not a noise floor.
pub(crate) const SILENCE_DB: f32 = -120.0;
/// The Blackman window's terms (Web Audio's, alpha 0.16).
const BLACKMAN: [f32; 3] = [0.42, 0.5, 0.08];

/// The meter, built once per dictation: its FFT plan, window and buffers, so a reading allocates nothing.
pub(crate) struct BandMeter {
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    /// Each band's bins, both ends included, as the old analyser picked them.
    bins: [RangeInclusive<usize>; 3],
}

impl BandMeter {
    pub(crate) fn new() -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(WINDOW_SAMPLES);
        let window = (0..WINDOW_SAMPLES)
            .map(|n| {
                let phase = std::f32::consts::TAU * n as f32 / WINDOW_SAMPLES as f32;
                BLACKMAN[0] - BLACKMAN[1] * phase.cos() + BLACKMAN[2] * (2.0 * phase).cos()
            })
            .collect();
        let bin_hz = SAMPLE_RATE as f32 / WINDOW_SAMPLES as f32;
        let last_bin = WINDOW_SAMPLES / 2 - 1;
        let bins = BAND_EDGES.map(|(low, high)| {
            ((low / bin_hz).floor() as usize).max(1)..=((high / bin_hz).ceil() as usize).min(last_bin)
        });
        Self {
            input: fft.make_input_vec(),
            spectrum: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            window,
            bins,
        }
    }

    /// Each band's loudness in the newest `WINDOW_SAMPLES` of `samples` (16 kHz mono; fewer are preceded by silence),
    /// in dB on the old analyser's scale.
    pub(crate) fn measure_bands(&mut self, samples: &[f32]) -> [f32; 3] {
        let newest = &samples[samples.len().saturating_sub(WINDOW_SAMPLES)..];
        let silent = WINDOW_SAMPLES - newest.len();
        self.input[..silent].fill(0.0);
        for ((input, sample), weight) in self.input[silent..].iter_mut().zip(newest).zip(&self.window[silent..]) {
            *input = sample * weight;
        }
        if self
            .fft
            .process_with_scratch(&mut self.input, &mut self.spectrum, &mut self.scratch)
            .is_err()
        {
            return [SILENCE_DB; 3];
        }
        let scale = (WINDOW_SAMPLES * WINDOW_SAMPLES) as f32;
        self.bins.clone().map(|bins| {
            let power: f32 = self.spectrum[bins].iter().map(|bin| bin.norm_sqr()).sum::<f32>() / scale;
            (10.0 * power.log10()).max(SILENCE_DB)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Horizon's noise floor (Swift `Horizon.noiseFloor`): a band below it draws as silence.
    const HORIZON_NOISE_FLOOR_DB: f32 = -60.0;
    /// A full-scale sine in its band on the old analyser's scale: 10·log10(¼ · mean square of the Blackman window).
    const FULL_SCALE_SINE_DB: f32 = -11.2;

    // T1 (B8): a full-scale 1 kHz tone reads the old analyser's level in its own band and stays below the Horizon's
    // floor in the others (a meter on another scale makes the copied Horizon thresholds wrong); silence reads the
    // minimum, not minus infinity.
    #[test]
    fn a_full_scale_tone_reads_the_old_analysers_level_in_its_band_only() {
        let mut meter = BandMeter::new();
        let tone: Vec<f32> = (0..WINDOW_SAMPLES)
            .map(|n| (std::f32::consts::TAU * 1_000.0 * n as f32 / SAMPLE_RATE as f32).sin())
            .collect();
        let [low, middle, high] = meter.measure_bands(&tone);
        assert!((middle - FULL_SCALE_SINE_DB).abs() <= 0.5, "middle {middle}");
        assert!(
            low < HORIZON_NOISE_FLOOR_DB && high < HORIZON_NOISE_FLOOR_DB,
            "{low} {high}"
        );
        assert_eq!(meter.measure_bands(&[0.0; WINDOW_SAMPLES]), [SILENCE_DB; 3]);
        assert_eq!(meter.measure_bands(&[]), [SILENCE_DB; 3]);
    }
}
