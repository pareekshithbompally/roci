//! The app's WAV and resampling: one writer, one reader, one resampler. The pipeline's audio is 16 kHz mono throughout.

use std::io::Cursor;

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler, WindowFunction};

use crate::{Error, Result};

/// The rate of every part, chunk and stream.
pub const SAMPLE_RATE: u32 = 16_000;
/// 16-bit PCM's full scale: one sample ÷ this is in [-1, 1].
pub(crate) const PCM16_SCALE: f32 = 32_768.0;
const RESAMPLE_CHUNK: usize = 1024;

fn to_internal(error: impl std::fmt::Display) -> Error {
    Error::Internal(error.to_string())
}

/// Mono samples at `rate` as a 16-bit WAV (each sample clamped to -1.0..=1.0).
pub fn encode_wav_at(samples: &[f32], rate: u32) -> Result<Vec<u8>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::with_capacity(44 + samples.len() * 2));
    let mut writer = hound::WavWriter::new(&mut bytes, spec).map_err(to_internal)?;
    for sample in samples {
        writer
            .write_sample((sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)
            .map_err(to_internal)?;
    }
    writer.finalize().map_err(to_internal)?;
    Ok(bytes.into_inner())
}

/// 16 kHz mono samples as a 16-bit WAV.
pub fn encode_wav(samples: &[f32]) -> Result<Vec<u8>> {
    encode_wav_at(samples, SAMPLE_RATE)
}

/// A WAV file's audio as mono samples in [-1, 1] (channels averaged) with its spec; each caller words the failure.
pub(crate) fn read_wav(bytes: &[u8]) -> std::result::Result<(Vec<f32>, hound::WavSpec), hound::Error> {
    let reader = hound::WavReader::new(Cursor::new(bytes))?;
    let spec = reader.spec();
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.into_samples::<f32>().collect::<std::result::Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = (1_i64 << (spec.bits_per_sample.saturating_sub(1))) as f32;
            reader
                .into_samples::<i32>()
                .map(|s| s.map(|v| v as f32 / scale))
                .collect::<std::result::Result<_, _>>()?
        }
    };
    let channels = usize::from(spec.channels.max(1));
    let mono = interleaved
        .chunks(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect();
    Ok((mono, spec))
}

/// A WAV file's audio as 16 kHz mono samples: channels averaged, other rates resampled; WAV only.
pub fn read_mono_samples(bytes: &[u8], kind: &str) -> Result<Vec<f32>> {
    let (mono, spec) = read_wav(bytes).map_err(|_| {
        Error::InvalidInput(format!(
            "This audio format can't be converted for local transcription ({kind})."
        ))
    })?;
    resample(&mono, spec.sample_rate, SAMPLE_RATE)
}

/// Resampling of audio that comes in pieces (rubato FFT), without the resampler's delay.
pub struct StreamResampler {
    resampler: Fft<f32>,
    /// Audio short of a whole block, until the next piece fills it.
    waiting: Vec<f32>,
    delay_remaining: usize,
}

impl StreamResampler {
    pub fn new(from: u32, to: u32) -> Result<Self> {
        let resampler = Fft::<f32>::new_custom(
            from as usize,
            to as usize,
            RESAMPLE_CHUNK,
            1,
            1,
            WindowFunction::BlackmanHarris2,
            FixedSync::Input,
        )
        .map_err(to_internal)?;
        Ok(Self {
            delay_remaining: resampler.output_delay(),
            resampler,
            waiting: Vec::new(),
        })
    }

    /// The next piece → the audio ready so far.
    pub fn push(&mut self, samples: &[f32]) -> Result<Vec<f32>> {
        self.waiting.extend_from_slice(samples);
        let whole = self.waiting.len() / RESAMPLE_CHUNK * RESAMPLE_CHUNK;
        let mut out = Vec::new();
        for chunk in self.waiting[..whole].chunks(RESAMPLE_CHUNK) {
            let input = InterleavedSlice::new(chunk, 1, chunk.len()).map_err(to_internal)?;
            out.extend(self.resampler.process(&input, None).map_err(to_internal)?.take_data());
        }
        self.waiting.drain(..whole);
        let skipped = self.delay_remaining.min(out.len());
        out.drain(..skipped);
        self.delay_remaining -= skipped;
        Ok(out)
    }

    /// No more audio → what was still held back, then a little silence.
    pub fn finish(mut self) -> Result<Vec<f32>> {
        let padding = vec![0.0; 2 * RESAMPLE_CHUNK - self.waiting.len()];
        self.push(&padding)
    }
}

/// Whole-clip resampling.
pub(crate) fn resample(samples: &[f32], from: u32, to: u32) -> Result<Vec<f32>> {
    if from == to || samples.is_empty() {
        return Ok(samples.to_vec());
    }
    let mut resampler = StreamResampler::new(from, to)?;
    let mut out = resampler.push(samples)?;
    out.extend(resampler.finish()?);
    out.truncate(samples.len() * to as usize / from as usize);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_a_16_khz_mono_wav_that_reads_back() {
        let samples = vec![0.5_f32; 1_600];
        let wav = encode_wav(&samples).unwrap();
        assert_eq!(wav.len(), 44 + 1_600 * 2);
        let back = read_mono_samples(&wav, "audio/wav").unwrap();
        assert_eq!(back.len(), 1_600);
        assert!((back[0] - 0.5).abs() < 0.001);
    }

    #[test]
    fn resampling_keeps_duration() {
        let one_second = vec![0.0f32; 24_000];
        assert_eq!(resample(&one_second, 24_000, 48_000).unwrap().len(), 48_000);
        assert_eq!(resample(&one_second, 24_000, 24_000).unwrap().len(), 24_000);
    }

    // A live stream's audio gains, loses or shifts samples where its pieces meet.
    #[test]
    fn audio_in_pieces_resamples_as_the_whole_clip_does() {
        let tone: Vec<f32> = (0..16_000).map(|n| (n as f32 * 0.05).sin() * 0.5).collect();
        let whole = resample(&tone, 16_000, 24_000).unwrap();
        let mut resampler = StreamResampler::new(16_000, 24_000).unwrap();
        let mut pieces = Vec::new();
        for piece in tone.chunks(700) {
            pieces.extend(resampler.push(piece).unwrap());
        }
        pieces.extend(resampler.finish().unwrap());
        assert_eq!(pieces[..whole.len()], whole[..]);
    }

    #[test]
    fn audio_that_is_not_wav_says_so() {
        let error = read_mono_samples(b"ID3not a wav", "audio/mpeg").unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid input: This audio format can't be converted for local transcription (audio/mpeg)."
        );
    }
}
