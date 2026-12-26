//! System voices via AVFAudio (Mac, iPhone, iPad): each chunk rendered to samples with Apple's word markers; Roci plays it.

use std::ptr::NonNull;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use block2::RcBlock;

use objc2::rc::Retained;
use objc2_avf_audio::{
    AVAudioBuffer, AVAudioCommonFormat, AVAudioPCMBuffer, AVSpeechSynthesisMarker, AVSpeechSynthesisMarkerMark,
    AVSpeechSynthesisVoice, AVSpeechSynthesisVoiceQuality, AVSpeechSynthesisVoiceTraits, AVSpeechSynthesizer,
    AVSpeechUtterance,
};
use objc2_foundation::{NSArray, NSString};

use super::VoiceOption;
use super::marks::{MarkSource, MarkUnit, SpeechMark, SpokenChunk};
use crate::transcription::audio::PCM16_SCALE;
use crate::{Error, Result};

/// The first voice listed: the one set in Spoken Content (no voice passed to AVFAudio).
const SYSTEM_VOICE: &str = "system";

/// How long macOS may take to send a chunk's first sound; now and then it never does, and asking again is all there is.
const START_WAIT: Duration = Duration::from_secs(5);

/// The system voice, then installed voices for `language`, best quality first, novelty voices left out.
pub(super) fn list_system_voices(language: &str) -> Vec<VoiceOption> {
    let system = VoiceOption {
        id: SYSTEM_VOICE.to_string(),
        name: "System voice".to_string(),
        ..VoiceOption::default()
    };
    std::iter::once(system).chain(list_installed_voices(language)).collect()
}

fn list_installed_voices(language: &str) -> Vec<VoiceOption> {
    let prefix = format!("{language}-");
    let mut found: Vec<(isize, VoiceOption)> = unsafe { AVSpeechSynthesisVoice::speechVoices() }
        .iter()
        .filter(|v| unsafe { v.language() }.to_string().starts_with(&prefix))
        .filter(|v| !unsafe { v.voiceTraits() }.contains(AVSpeechSynthesisVoiceTraits::IsNoveltyVoice))
        .map(|v| {
            let quality = unsafe { v.quality() };
            let option = VoiceOption {
                id: unsafe { v.identifier() }.to_string(),
                name: unsafe { v.name() }.to_string(),
                detail: to_quality_label(quality).map(str::to_string),
                languages: vec![unsafe { v.language() }.to_string()],
                ..VoiceOption::default()
            };
            (quality.0, option)
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    found.into_iter().map(|(_, voice)| voice).collect()
}

fn to_quality_label(quality: AVSpeechSynthesisVoiceQuality) -> Option<&'static str> {
    match quality {
        AVSpeechSynthesisVoiceQuality::Premium => Some("Premium"),
        AVSpeechSynthesisVoiceQuality::Enhanced => Some("Enhanced"),
        _ => None,
    }
}

/// What rendering one utterance sends back: audio buffers, word markers, then its end (an empty buffer).
enum Rendered {
    Audio(RenderedAudio),
    Words(Vec<WordMarker>),
    Done,
}

/// One buffer: the first channel's samples as floats in [-1, 1], its rate, and its bytes per frame (markers count bytes).
struct RenderedAudio {
    samples: Vec<f32>,
    rate: u32,
    bytes_per_frame: usize,
}

/// A word AVFAudio marks: where it sits in the utterance (UTF-16 units) and the audio byte it starts at.
struct WordMarker {
    start: usize,
    length: usize,
    byte_offset: usize,
}

/// A rendered buffer's first channel (float or 16-bit PCM, interleaved or not); the end of the utterance when empty.
fn read_rendered(buffer: &AVAudioBuffer) -> Rendered {
    let Some(pcm) = buffer.downcast_ref::<AVAudioPCMBuffer>() else {
        return Rendered::Done;
    };
    let frames = unsafe { pcm.frameLength() as usize };
    if frames == 0 {
        return Rendered::Done;
    }
    let format = unsafe { pcm.format() };
    let rate = unsafe { format.sampleRate() as u32 };
    let step = if unsafe { format.isInterleaved() } {
        unsafe { format.channelCount() as usize }
    } else {
        1
    };
    let (samples, bytes_per_sample) = match unsafe { format.commonFormat() } {
        AVAudioCommonFormat::PCMFormatFloat32 => {
            let channel = unsafe { *pcm.floatChannelData() }.as_ptr();
            ((0..frames).map(|i| unsafe { *channel.add(i * step) }).collect(), 4)
        }
        AVAudioCommonFormat::PCMFormatInt16 => {
            let channel = unsafe { *pcm.int16ChannelData() }.as_ptr();
            let read = |i: usize| f32::from(unsafe { *channel.add(i * step) }) / PCM16_SCALE;
            ((0..frames).map(read).collect(), 2)
        }
        _ => (Vec::new(), 2),
    };
    Rendered::Audio(RenderedAudio {
        samples,
        rate,
        bytes_per_frame: bytes_per_sample * step,
    })
}

/// The word markers among AVFAudio's markers.
fn read_words(markers: &NSArray<AVSpeechSynthesisMarker>) -> Rendered {
    let words = markers
        .iter()
        .filter(|marker| unsafe { marker.mark() } == AVSpeechSynthesisMarkerMark::Word)
        .map(|marker| {
            let range = unsafe { marker.textRange() };
            WordMarker {
                start: range.location,
                length: range.length,
                byte_offset: unsafe { marker.byteSampleOffset() },
            }
        })
        .collect();
    Rendered::Words(words)
}

/// The macOS voice `id`; an error once it was removed, as another voice isn't what was asked for.
fn find_voice(id: &str) -> Result<Retained<AVSpeechSynthesisVoice>> {
    unsafe { AVSpeechSynthesisVoice::voiceWithIdentifier(&NSString::from_str(id)) }
        .ok_or_else(|| Error::NotFound("Your voice is no longer on this Mac. Choose another in Settings".into()))
}

/// One chunk rendered in `voice` with Apple's word marks, unplayed, asked for once more when macOS never starts; call off the main thread (buffers come there).
pub(super) fn render_system_chunk(text: &str, voice: Option<&str>, limit: Duration) -> Result<SpokenChunk> {
    match render_once(text, voice, limit) {
        Err(Error::Unavailable(reason)) => {
            tracing::warn!("{reason}; asking again");
            render_once(text, voice, limit)
        }
        rendered => rendered,
    }
}

/// One try at a chunk, given up once `limit` passes, or `START_WAIT` with no sound begun.
fn render_once(text: &str, voice: Option<&str>, limit: Duration) -> Result<SpokenChunk> {
    let voice = voice.filter(|id| *id != SYSTEM_VOICE).map(find_voice).transpose()?;
    let synthesizer = unsafe { AVSpeechSynthesizer::new() };
    let (sender, inbox) = mpsc::channel();
    let marked = sender.clone();
    let on_buffer = RcBlock::new(move |buffer: NonNull<AVAudioBuffer>| {
        let _ = sender.send(read_rendered(unsafe { buffer.as_ref() })); // rendering may have been given up
    });
    let on_markers = RcBlock::new(move |markers: NonNull<NSArray<AVSpeechSynthesisMarker>>| {
        let _ = marked.send(read_words(unsafe { markers.as_ref() }));
    });
    unsafe {
        synthesizer.writeUtterance_toBufferCallback_toMarkerCallback(
            &build_utterance(text, voice.as_deref()),
            RcBlock::as_ptr(&on_buffer),
            RcBlock::as_ptr(&on_markers),
        )
    };
    let (audio, words) = collect_rendered(&inbox, limit)?;
    let mut spoken = SpokenChunk::sentence(text, audio.samples, audio.rate);
    spoken.add_words(to_word_marks(text, &words, audio.rate, audio.bytes_per_frame));
    Ok(spoken)
}

/// The utterance's audio joined and its word markers, once its end arrives.
fn collect_rendered(inbox: &mpsc::Receiver<Rendered>, limit: Duration) -> Result<(RenderedAudio, Vec<WordMarker>)> {
    let mut audio = RenderedAudio {
        samples: Vec::new(),
        rate: 0,
        bytes_per_frame: 2,
    };
    let mut words = Vec::new();
    let asked = Instant::now();
    loop {
        let has_begun = !audio.samples.is_empty();
        let wait = if has_begun { limit } else { limit.min(START_WAIT) };
        match inbox.recv_timeout(wait.saturating_sub(asked.elapsed())) {
            Ok(Rendered::Audio(more)) => {
                audio.samples.extend(more.samples);
                audio.rate = more.rate;
                audio.bytes_per_frame = more.bytes_per_frame;
            }
            Ok(Rendered::Words(more)) => words.extend(more),
            Ok(Rendered::Done) => return Ok((audio, words)),
            Err(_) if !has_begun => return Err(Error::Unavailable("The Mac's voice didn't start".into())),
            Err(_) => return Err(Error::Internal("The system voice didn't render this".into())),
        }
    }
}

/// AVFAudio's word markers as word marks: the UTF-16 range read from the chunk's text, the byte offset as a time.
fn to_word_marks(text: &str, words: &[WordMarker], rate: u32, bytes_per_frame: usize) -> Vec<SpeechMark> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let frames_per_ms = f64::from(rate) / 1000.0;
    words
        .iter()
        .filter_map(|word| {
            let span = units.get(word.start..word.start + word.length)?;
            let frame = (word.byte_offset / bytes_per_frame.max(1)) as f64;
            let offset = String::from_utf16_lossy(&units[..word.start]).chars().count();
            Some(SpeechMark {
                text: String::from_utf16_lossy(span),
                offset: u32::try_from(offset).unwrap_or(u32::MAX),
                at_ms: (frame / frames_per_ms.max(f64::MIN_POSITIVE)) as u64,
                unit: MarkUnit::Word,
                source: MarkSource::Native,
            })
        })
        .collect()
}

/// One chunk to speak: in `voice`, or with the Spoken Content voice and rate.
fn build_utterance(text: &str, voice: Option<&AVSpeechSynthesisVoice>) -> Retained<AVSpeechUtterance> {
    let utterance = unsafe { AVSpeechUtterance::speechUtteranceWithString(&NSString::from_str(text)) };
    match voice {
        Some(voice) => unsafe { utterance.setVoice(Some(voice)) },
        None => unsafe { utterance.setPrefersAssistiveTechnologySettings(true) },
    }
    utterance
}
