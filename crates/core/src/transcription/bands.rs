//! The voice band meter: how loud the low, middle and high voice bands are in a slice of 16 kHz mono audio, in dBFS
//! (a full-scale sine reads 0). The dictation sends it about 60 times a second; the app's field draws from it.

use realfft::RealFftPlanner;

use super::audio::SAMPLE_RATE;

/// The voice bands, Hz, low edge included: the voice's body, its vowels, and its consonants.
const BAND_EDGES: [(f32, f32); 3] = [(80.0, 350.0), (350.0, 2200.0), (2200.0, 7500.0)];
/// A band never reads quieter than this (silence reads here).
const NOISE_FLOOR_DBFS: f32 = -60.0;
/// The most recent samples one reading looks at (64 ms at 16 kHz).
pub(crate) const WINDOW_SAMPLES: usize = 1024;

/// Each band's loudness in `samples` (16 kHz mono), in dBFS, never below the noise floor.
pub(crate) fn measure_bands(samples: &[f32]) -> [f32; 3] {
    let len = samples.len();
    if len == 0 {
        return [NOISE_FLOOR_DBFS; 3];
    }
    // A Hann window, so a tone's energy stays in its own band.
    let window: Vec<f32> = (0..len)
        .map(|n| 0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / len as f32).cos())
        .collect();
    let window_energy: f32 = window.iter().map(|w| w * w).sum();
    let mut input: Vec<f32> = samples.iter().zip(&window).map(|(s, w)| s * w).collect();
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(len);
    let mut spectrum = fft.make_output_vec();
    if fft.process(&mut input, &mut spectrum).is_err() {
        return [NOISE_FLOOR_DBFS; 3];
    }
    let bin_hz = SAMPLE_RATE as f32 / len as f32;
    BAND_EDGES.map(|(low, high)| {
        let energy: f32 = spectrum
            .iter()
            .enumerate()
            .filter(|(bin, _)| (low..high).contains(&(*bin as f32 * bin_hz)))
            .map(|(_, value)| value.norm_sqr())
            .sum();
        // Parseval: the band's mean square, one-sided spectrum, the window's energy taken out.
        let mean_square = 2.0 * energy / (len as f32 * window_energy);
        // A sine's mean square is half its peak's square: a full-scale sine reads 0 dBFS.
        (10.0 * (2.0 * mean_square).log10()).max(NOISE_FLOOR_DBFS)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, amplitude: f32) -> Vec<f32> {
        (0..WINDOW_SAMPLES)
            .map(|n| amplitude * (std::f32::consts::TAU * hz * n as f32 / SAMPLE_RATE as f32).sin())
            .collect()
    }

    // T1: a tone lights its own band at its level and leaves the others at the floor (a voice drawn in the wrong
    // ribbon, or a meter off by a scale).
    #[test]
    fn a_tone_reads_its_level_in_its_own_band_only() {
        let cases = [
            (sine(200.0, 1.0), 0, 0.0),
            (sine(1_000.0, 0.1), 1, -20.0),
            (sine(4_000.0, 0.03), 2, -30.5),
        ];
        for (samples, band, level) in cases {
            let bands = measure_bands(&samples);
            assert!((bands[band] - level).abs() < 0.5, "band {band}: {bands:?}");
            for (other, reading) in bands.iter().enumerate().filter(|(other, _)| *other != band) {
                assert!(
                    *reading <= (level - 30.0).max(NOISE_FLOOR_DBFS),
                    "band {other} leaked: {bands:?}"
                );
            }
        }
        assert_eq!(measure_bands(&[0.0; WINDOW_SAMPLES]), [NOISE_FLOOR_DBFS; 3]);
        assert_eq!(measure_bands(&sine(1_000.0, 1e-5))[1], NOISE_FLOOR_DBFS);
        assert_eq!(measure_bands(&[]), [NOISE_FLOOR_DBFS; 3]);
    }
}
