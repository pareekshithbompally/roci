//! Incremental resampling of any device rate to the 16 kHz every track records at.

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler, WindowFunction};

use super::SAMPLE_RATE;

const CHUNK_SIZE: usize = 1024;

/// Incremental 16 kHz resampling for long recordings, excluding the resampler delay.
pub(crate) struct StreamingResampler {
    resampler: Option<Fft<f32>>,
    input: Vec<f32>,
    delay_remaining: usize,
}

impl StreamingResampler {
    pub(crate) fn new(source_rate: u32) -> Result<Self, String> {
        let resampler = (source_rate != SAMPLE_RATE)
            .then(|| {
                Fft::new_custom(
                    source_rate as usize,
                    SAMPLE_RATE as usize,
                    CHUNK_SIZE,
                    1,
                    1,
                    WindowFunction::BlackmanHarris2,
                    FixedSync::Input,
                )
                .map_err(|error| error.to_string())
            })
            .transpose()?;
        let delay_remaining = resampler.as_ref().map_or(0, Fft::output_delay);
        Ok(Self {
            resampler,
            input: Vec::with_capacity(CHUNK_SIZE),
            delay_remaining,
        })
    }

    pub(crate) fn push(&mut self, mut samples: &[f32]) -> Vec<f32> {
        let Some(resampler) = &mut self.resampler else {
            return samples.to_vec();
        };
        let mut output = Vec::new();
        while !samples.is_empty() {
            let take = samples.len().min(CHUNK_SIZE - self.input.len());
            self.input.extend_from_slice(&samples[..take]);
            samples = &samples[take..];
            if self.input.len() == CHUNK_SIZE {
                match resample_chunk(resampler, &self.input) {
                    Ok(resampled) => output.extend(resampled),
                    Err(error) => tracing::error!(%error, "fixed-rate resampling failed; chunk dropped"),
                }
                self.input.clear();
            }
        }
        self.trim_delay(output)
    }

    fn trim_delay(&mut self, mut output: Vec<f32>) -> Vec<f32> {
        let trimmed = self.delay_remaining.min(output.len());
        output.drain(..trimmed);
        self.delay_remaining -= trimmed;
        output
    }
}

/// Resamples one full mono chunk; a full mono chunk always fits its slice and fixed-rate resampling succeeds, so an
/// error here is a bug.
fn resample_chunk(resampler: &mut Fft<f32>, samples: &[f32]) -> Result<Vec<f32>, String> {
    let input = InterleavedSlice::new(samples, 1, samples.len()).map_err(|error| error.to_string())?;
    Ok(resampler
        .process(&input, None)
        .map_err(|error| error.to_string())?
        .take_data())
}
