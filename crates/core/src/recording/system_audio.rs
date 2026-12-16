//! System audio: a Core Audio process tap, with ScreenCaptureKit when the tap is not authorized.

use std::ffi::CStr;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_core_audio::{
    AudioDeviceCreateIOProcIDWithBlock, AudioDeviceDestroyIOProcID, AudioDeviceIOProcID, AudioDeviceStart,
    AudioDeviceStop, AudioHardwareCreateAggregateDevice, AudioHardwareCreateProcessTap,
    AudioHardwareDestroyAggregateDevice, AudioHardwareDestroyProcessTap, AudioObjectGetPropertyData, AudioObjectID,
    AudioObjectPropertyAddress, CATapDescription, CATapMuteBehavior, kAudioAggregateDeviceIsPrivateKey,
    kAudioAggregateDeviceNameKey, kAudioAggregateDeviceTapAutoStartKey, kAudioAggregateDeviceTapListKey,
    kAudioAggregateDeviceUIDKey, kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioSubTapDriftCompensationKey, kAudioSubTapUIDKey, kAudioTapPropertyFormat,
};
use objc2_core_audio_types::{
    AudioBuffer, AudioBufferList, AudioStreamBasicDescription, AudioTimeStamp, kAudioFormatFlagIsFloat,
    kAudioFormatFlagIsNonInterleaved,
};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};
use parking_lot::Mutex;
use screencapturekit::prelude::*;
use screencapturekit::stream::delegate_trait::ErrorHandler;

use super::SAMPLE_RATE;
use super::capture::{LiveSource, POLL_INTERVAL, PacketSink, To16k};
use super::core_audio::find_own_audio_object;
use super::microphone::{get_audio_service_restart_generation, watch_input_devices};
use super::output::{OutputWatch, is_output_playing};
use super::permissions::macos::{
    SystemAudioAuthorization, get_system_audio_authorization, is_screen_recording_permitted,
};
use super::tap_watch::{SilenceWatch, StallWatch};
use crate::transcription::audio::PCM16_SCALE;
use crate::{Error, Result};

const TAP_QUEUE_CAPACITY: usize = 512;

/// Taps in a row that never carried sound before ScreenCaptureKit, when allowed, records instead.
const UNHEARD_TAP_LIMIT: u32 = 3;
/// A changed output settles this long before the tap is replaced: Bluetooth reports several changes as one switch.
const ROUTE_SETTLE_TIME: Duration = Duration::from_millis(150);

/// Opens one recording's system audio, again after each failure.
#[derive(Default)]
pub(super) struct SystemAudioOpener {
    /// Taps opened since one last carried sound.
    unheard_taps: Arc<AtomicU32>,
}

impl SystemAudioOpener {
    pub(super) fn open(&self, sink: &PacketSink) -> Result<Box<dyn LiveSource>> {
        let screen_permitted = is_screen_recording_permitted();
        if self.should_tap(get_system_audio_authorization(), screen_permitted) {
            self.unheard_taps.fetch_add(1, Ordering::Relaxed);
            match ProcessTapSource::start(self.unheard_taps.clone()) {
                Ok(source) => return Ok(Box::new(source)),
                Err(error) if screen_permitted => {
                    tracing::warn!(%error, "could not start the system audio tap; using ScreenCaptureKit");
                }
                Err(error) => return Err(error),
            }
        }
        if !screen_permitted {
            return Err(Error::Unavailable(
                "Allow this app under System Settings › Privacy & Security › Screen & System Audio Recording".into(),
            ));
        }
        // If this ends too, the tap gets another chance.
        self.unheard_taps.store(0, Ordering::Relaxed);
        ScreenCaptureSource::start(sink).map(|source| Box::new(source) as Box<dyn LiveSource>)
    }

    fn should_tap(&self, authorization: SystemAudioAuthorization, screen_permitted: bool) -> bool {
        let gave_up = screen_permitted && self.unheard_taps.load(Ordering::Relaxed) >= UNHEARD_TAP_LIMIT;
        match authorization {
            SystemAudioAuthorization::Granted | SystemAudioAuthorization::Unknown => !gave_up,
            // Undecided: the tap makes macOS ask; with Screen Recording already allowed, that records instead.
            SystemAudioAuthorization::NotDetermined => !screen_permitted,
            SystemAudioAuthorization::Denied => false,
        }
    }
}

/// One running process tap and the private device that reads it.
struct Tap {
    tap: AudioObjectID,
    aggregate: AudioObjectID,
    io_proc: AudioDeviceIOProcID,
    buffers: Receiver<Vec<f32>>,
    callbacks: Arc<AtomicU64>,
    format_error: Arc<AtomicBool>,
    sample_rate: u32,
}

/// The tap every capture and every ask makes: mono, the whole system minus this app's own sounds, private, unmuted.
fn describe_tap() -> Retained<CATapDescription> {
    let excluded = find_own_audio_object()
        .map(|object| vec![NSNumber::new_u32(object)])
        .unwrap_or_default();
    let excluded = NSArray::from_retained_slice(&excluded);
    // SAFETY: Standard CATapDescription initialization and setters.
    unsafe {
        let description = CATapDescription::initMonoGlobalTapButExcludeProcesses(CATapDescription::alloc(), &excluded);
        description.setName(&NSString::from_str("Meeting system audio"));
        description.setPrivate(true);
        description.setMuteBehavior(CATapMuteBehavior::Unmuted);
        description
    }
}

/// Asks for System Audio Recording the way Apple documents it: creating a process tap shows macOS's prompt the first
/// time; the tap is destroyed at once.
pub(crate) fn request_system_audio() {
    let description = describe_tap();
    let mut tap: AudioObjectID = 0;
    // SAFETY: `description` is a valid tap description; `tap` is writable, and destroyed only once it was made.
    unsafe {
        if AudioHardwareCreateProcessTap(Some(&description), &mut tap) == 0 {
            AudioHardwareDestroyProcessTap(tap);
        }
    }
}

impl Tap {
    fn start() -> Result<Self> {
        let description = describe_tap();
        let mut tap: AudioObjectID = 0;
        // SAFETY: `description` is a valid tap description; `tap` is writable.
        check_status(
            unsafe { AudioHardwareCreateProcessTap(Some(&description), &mut tap) },
            "could not create the system audio tap",
        )?;
        let (sender, buffers) = mpsc::sync_channel::<Vec<f32>>(TAP_QUEUE_CAPACITY);
        let mut source = Self {
            tap,
            aggregate: 0,
            io_proc: None,
            buffers,
            callbacks: Arc::new(AtomicU64::new(0)),
            format_error: Arc::new(AtomicBool::new(false)),
            sample_rate: 0,
        };
        let format = read_tap_format(tap)?;
        if format.mFormatFlags & kAudioFormatFlagIsFloat == 0 || format.mBitsPerChannel != 32 {
            return Err(Error::Internal(format!(
                "unsupported system audio tap format (flags {:#x}, {} bits)",
                format.mFormatFlags, format.mBitsPerChannel
            )));
        }
        let rate = format.mSampleRate.round() as u32;
        source.sample_rate = rate;
        // SAFETY: Reading the UUID of a live description.
        let tap_uid = unsafe { description.UUID() }.UUIDString();
        // The UID only has to differ per concurrent tap, and a replacement overlaps the one it replaces.
        source.aggregate = create_tap_aggregate(
            &tap_uid,
            "Meeting System Audio",
            &format!("meeting-tap.{}.{tap}", std::process::id()),
        )?;

        let channels = format.mChannelsPerFrame.max(1) as usize;
        let non_interleaved = format.mFormatFlags & kAudioFormatFlagIsNonInterleaved != 0;
        let callbacks = source.callbacks.clone();
        let format_error = source.format_error.clone();
        let block = RcBlock::new(
            move |_now: NonNull<AudioTimeStamp>,
                  input: NonNull<AudioBufferList>,
                  _input_time: NonNull<AudioTimeStamp>,
                  _output: NonNull<AudioBufferList>,
                  _output_time: NonNull<AudioTimeStamp>| {
                callbacks.fetch_add(1, Ordering::Relaxed);
                // SAFETY: Core Audio passes a valid buffer list for this cycle.
                match unsafe { mix_to_mono(input, channels, non_interleaved) } {
                    Some(samples) => {
                        let _ = sender.try_send(samples);
                    }
                    None => format_error.store(true, Ordering::Relaxed),
                }
            },
        );
        let mut io_proc: AudioDeviceIOProcID = None;
        // SAFETY: The aggregate exists; Core Audio copies the block.
        check_status(
            unsafe {
                AudioDeviceCreateIOProcIDWithBlock(
                    NonNull::from(&mut io_proc),
                    source.aggregate,
                    None,
                    RcBlock::as_ptr(&block),
                )
            },
            "could not attach to the system audio tap",
        )?;
        source.io_proc = io_proc;
        // SAFETY: Starting the IOProc created above.
        check_status(
            unsafe { AudioDeviceStart(source.aggregate, source.io_proc) },
            "could not start the system audio tap",
        )?;
        tracing::info!(rate, channels, "system audio tap started");
        Ok(source)
    }

    /// Waits briefly for audio; nothing arriving is not an error, as a quiet Mac sends none.
    fn wait_for_samples(&self) -> std::result::Result<Vec<f32>, String> {
        match self.buffers.recv_timeout(POLL_INTERVAL) {
            Ok(mut samples) => {
                samples.extend(self.take_samples());
                Ok(samples)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(Vec::new()),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err("system audio tap disconnected".into()),
        }
    }

    /// Everything delivered and not yet taken.
    fn take_samples(&self) -> Vec<f32> {
        self.buffers.try_iter().flatten().collect()
    }
}

/// Whole-system output minus this app's own sounds, through a tap replaced in place when the output changes.
struct ProcessTapSource {
    tap: Tap,
    resample: To16k,
    seen_callbacks: u64,
    stall: StallWatch,
    silence: SilenceWatch,
    output: OutputWatch,
    /// When to replace the tap, once a changed output has settled.
    replace_at: Option<Instant>,
    /// The [`get_audio_service_restart_generation`] the tap was made at.
    restart_generation: u64,
    unheard_taps: Arc<AtomicU32>,
}

// SAFETY: The object IDs, IOProc handle and listener blocks are used only by the owning supervisor thread.
unsafe impl Send for ProcessTapSource {}

impl ProcessTapSource {
    fn start(unheard_taps: Arc<AtomicU32>) -> Result<Self> {
        watch_input_devices();
        let restart_generation = get_audio_service_restart_generation();
        // Listening starts first, so a change while the tap opens is not missed.
        let output = OutputWatch::start();
        let tap = Tap::start()?;
        Ok(Self {
            resample: To16k::new(tap.sample_rate)?,
            silence: SilenceWatch::new(tap.sample_rate),
            stall: StallWatch::new(Instant::now()),
            seen_callbacks: 0,
            tap,
            output,
            replace_at: None,
            restart_generation,
            unheard_taps,
        })
    }

    /// Moves to a tap on the output of now, started before the old one ends so little is lost.
    fn replace_tap(&mut self, sink: &PacketSink) -> Result<()> {
        self.output.follow_default_device();
        let tap = Tap::start()?;
        let resample = To16k::new(tap.sample_rate)?;
        let last = self.tap.take_samples();
        // The old tap already delivered what the new one heard beside it; a silent old one delivered nothing.
        if !last.is_empty() {
            tap.take_samples();
        }
        self.forward(&last, sink);
        self.silence = SilenceWatch::new(tap.sample_rate);
        self.stall.rearm(Instant::now());
        self.seen_callbacks = 0;
        self.resample = resample;
        self.tap = tap;
        Ok(())
    }

    fn forward(&mut self, samples: &[f32], sink: &PacketSink) {
        if samples.is_empty() {
            return;
        }
        if samples.iter().any(|sample| *sample != 0.0) {
            self.unheard_taps.store(0, Ordering::Relaxed);
        }
        sink.send(&mut self.resample, samples, None);
    }

    /// Schedules a replacement when the output changed, or at once when the tap carries only zeros after sound.
    fn schedule_replacement(&mut self, samples: &[f32], now: Instant) {
        if self.output.take_route_change() {
            self.replace_at = Some(now + ROUTE_SETTLE_TIME);
        } else if self.silence.is_lost(samples) {
            self.replace_at.get_or_insert(now);
        }
    }

    /// Whether the tap delivered or playback changed since last asked.
    fn take_activity(&mut self) -> bool {
        let callbacks = self.tap.callbacks.load(Ordering::Relaxed);
        let delivered = callbacks != self.seen_callbacks;
        self.seen_callbacks = callbacks;
        self.output.take_playback_change() || delivered
    }
}

impl LiveSource for ProcessTapSource {
    fn poll(&mut self, sink: &PacketSink) -> std::result::Result<(), String> {
        let samples = self.tap.wait_for_samples()?;
        self.forward(&samples, sink);
        if self.tap.format_error.load(Ordering::Relaxed) {
            return Err("system audio tap delivered an unsupported buffer".into());
        }
        if get_audio_service_restart_generation() != self.restart_generation {
            return Err("the audio service restarted".into());
        }
        let now = Instant::now();
        self.schedule_replacement(&samples, now);
        if self.replace_at.take_if(|at| now >= *at).is_some() {
            tracing::info!("replacing the system audio tap");
            return self.replace_tap(sink).map_err(|error| error.to_string());
        }
        if self.take_activity() {
            self.stall.rearm(now);
        }
        if self.stall.is_stalled(now, is_output_playing) {
            return Err("system audio tap stopped delivering audio".into());
        }
        Ok(())
    }

    fn describe(&self) -> &'static str {
        "core-audio-tap"
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        // SAFETY: Each identifier was created here and is torn down once, in reverse order of creation.
        unsafe {
            if self.aggregate != 0 {
                if self.io_proc.is_some() {
                    AudioDeviceStop(self.aggregate, self.io_proc);
                    AudioDeviceDestroyIOProcID(self.aggregate, self.io_proc);
                }
                AudioHardwareDestroyAggregateDevice(self.aggregate);
            }
            if self.tap != 0 {
                AudioHardwareDestroyProcessTap(self.tap);
            }
        }
    }
}

fn check_status(status: i32, context: &str) -> Result<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(Error::Internal(format!("{context} (OSStatus {status})")))
    }
}

fn read_tap_format(tap: AudioObjectID) -> Result<AudioStreamBasicDescription> {
    let mut format = AudioStreamBasicDescription {
        mSampleRate: 0.0,
        mFormatID: 0,
        mFormatFlags: 0,
        mBytesPerPacket: 0,
        mFramesPerPacket: 0,
        mBytesPerFrame: 0,
        mChannelsPerFrame: 0,
        mBitsPerChannel: 0,
        mReserved: 0,
    };
    let mut size = size_of::<AudioStreamBasicDescription>() as u32;
    let address = AudioObjectPropertyAddress {
        mSelector: kAudioTapPropertyFormat,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    // SAFETY: The output buffer is one AudioStreamBasicDescription.
    check_status(
        unsafe {
            AudioObjectGetPropertyData(
                tap,
                NonNull::from(&address),
                0,
                std::ptr::null(),
                NonNull::from(&mut size),
                NonNull::from(&mut format).cast(),
            )
        },
        "could not read the system audio tap format",
    )?;
    if format.mSampleRate <= 0.0 {
        return Err(Error::Internal("system audio tap reported no sample rate".into()));
    }
    Ok(format)
}

fn cast_object<T: objc2::Message>(value: Retained<T>) -> Retained<AnyObject> {
    // SAFETY: Every Objective-C object is an `AnyObject`.
    unsafe { Retained::cast_unchecked(value) }
}

/// A private aggregate device reading one process tap; `uid` must differ per concurrent tap.
fn create_tap_aggregate(tap_uid: &NSString, name: &str, uid: &str) -> Result<AudioObjectID> {
    fn key(name: &CStr) -> Retained<NSString> {
        NSString::from_str(name.to_str().unwrap_or_default())
    }
    let sub_tap: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_retained_objects(
        &[&*key(kAudioSubTapUIDKey), &*key(kAudioSubTapDriftCompensationKey)],
        &[
            cast_object(NSString::from_str(&tap_uid.to_string())),
            cast_object(NSNumber::new_bool(true)),
        ],
    );
    let taps = NSArray::from_retained_slice(&[sub_tap]);
    let description: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::from_retained_objects(
        &[
            &*key(kAudioAggregateDeviceNameKey),
            &*key(kAudioAggregateDeviceUIDKey),
            &*key(kAudioAggregateDeviceIsPrivateKey),
            &*key(kAudioAggregateDeviceTapAutoStartKey),
            &*key(kAudioAggregateDeviceTapListKey),
        ],
        &[
            cast_object(NSString::from_str(name)),
            cast_object(NSString::from_str(uid)),
            cast_object(NSNumber::new_bool(true)),
            cast_object(NSNumber::new_bool(true)),
            cast_object(taps),
        ],
    );
    let mut aggregate: AudioObjectID = 0;
    // SAFETY: NSDictionary is toll-free bridged to CFDictionary.
    let dictionary: &CFDictionary = unsafe { &*(Retained::as_ptr(&description) as *const CFDictionary) };
    check_status(
        unsafe { AudioHardwareCreateAggregateDevice(dictionary, NonNull::from(&mut aggregate)) },
        "could not create the system audio device",
    )?;
    Ok(aggregate)
}

/// Mixes one IO cycle's buffers to mono; safety: `list` must be a valid `AudioBufferList` of f32 samples.
unsafe fn mix_to_mono(list: NonNull<AudioBufferList>, channels: usize, non_interleaved: bool) -> Option<Vec<f32>> {
    let list = unsafe { list.as_ref() };
    let count = list.mNumberBuffers as usize;
    let buffers: &[AudioBuffer] = unsafe { std::slice::from_raw_parts(list.mBuffers.as_ptr(), count) };
    let float_slice = |buffer: &AudioBuffer| -> Option<&[f32]> {
        if buffer.mData.is_null() {
            return Some(&[]);
        }
        let len = buffer.mDataByteSize as usize / size_of::<f32>();
        Some(unsafe { std::slice::from_raw_parts(buffer.mData.cast::<f32>(), len) })
    };
    match buffers {
        [] => Some(Vec::new()),
        [buffer] => {
            let interleaved = (buffer.mNumberChannels as usize).max(1);
            let samples = float_slice(buffer)?;
            if interleaved == 1 {
                return Some(samples.to_vec());
            }
            Some(
                samples
                    .chunks_exact(interleaved)
                    .map(|frame| frame.iter().sum::<f32>() / interleaved as f32)
                    .collect(),
            )
        }
        many if non_interleaved || many.len() == channels => {
            let planes: Vec<&[f32]> = many.iter().map(float_slice).collect::<Option<_>>()?;
            let frames = planes.iter().map(|plane| plane.len()).min().unwrap_or(0);
            Some(
                (0..frames)
                    .map(|frame| planes.iter().map(|plane| plane[frame]).sum::<f32>() / planes.len() as f32)
                    .collect(),
            )
        }
        _ => None,
    }
}

/// ScreenCaptureKit system audio when the tap is unavailable; needs a display, so sleep can end it.
struct ScreenCaptureSource {
    stream: SCStream,
    error: Arc<Mutex<Option<String>>>,
}

impl ScreenCaptureSource {
    fn start(sink: &PacketSink) -> Result<Self> {
        let content = SCShareableContent::get()
            .map_err(|error| Error::Internal(format!("could not enumerate screen content: {error}")))?;
        let display = content
            .displays()
            .into_iter()
            .next()
            .ok_or_else(|| Error::Unavailable("no display is available for system audio capture".into()))?;
        let filter = SCContentFilter::create()
            .with_display(&display)
            .with_excluding_windows(&[])
            .build()
            .map_err(|error| Error::Internal(format!("could not build meeting capture filter: {error}")))?;
        let config = SCStreamConfiguration::new()
            .with_width(2)
            .with_height(2)
            .with_captures_audio(true)
            .with_excludes_current_process_audio(true)
            .with_sample_rate(SAMPLE_RATE as i32)
            .with_channel_count(1);
        let error = Arc::new(Mutex::new(None::<String>));
        let delegate_error = error.clone();
        let mut stream = SCStream::new_with_delegate(
            &filter,
            &config,
            ErrorHandler::new(move |stream_error| {
                *delegate_error.lock() = Some(stream_error.to_string());
            }),
        )
        .map_err(|error| Error::Internal(format!("could not create meeting capture stream: {error}")))?;
        let handler_sink = sink.clone();
        let resamplers = Mutex::new(None::<To16k>);
        stream
            .add_output_handler(
                move |sample: CMSampleBuffer, _| {
                    let pts_us = convert_media_time_us(sample.presentation_timestamp());
                    let Some(rate) = sample
                        .format_description()
                        .and_then(|format| format.audio_sample_rate())
                        .map(|rate| rate.round() as u32)
                    else {
                        handler_sink.drops.fetch_add(1, Ordering::Relaxed);
                        return;
                    };
                    let Some(samples) = decode_audio(&sample) else {
                        handler_sink.drops.fetch_add(1, Ordering::Relaxed);
                        return;
                    };
                    let mut resampler = resamplers.lock();
                    if resampler.as_ref().is_none_or(|current| current.rate != rate) {
                        *resampler = To16k::new(rate).ok();
                    }
                    if let Some(resampler) = resampler.as_mut() {
                        handler_sink.send(resampler, &samples, pts_us);
                    }
                },
                SCStreamOutputType::Audio,
            )
            .map_err(|error| Error::Internal(format!("ScreenCaptureKit rejected the audio output: {error}")))?;
        stream
            .start_capture()
            .map_err(|error| Error::Internal(format!("could not start meeting capture: {error}")))?;
        Ok(Self { stream, error })
    }
}

impl LiveSource for ScreenCaptureSource {
    fn poll(&mut self, _sink: &PacketSink) -> std::result::Result<(), String> {
        thread::sleep(POLL_INTERVAL);
        match self.error.lock().take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    fn describe(&self) -> &'static str {
        "screencapturekit"
    }
}

impl Drop for ScreenCaptureSource {
    fn drop(&mut self) {
        let _ = self.stream.stop_capture();
    }
}

fn convert_media_time_us(time: CMTime) -> Option<i64> {
    if !time.is_valid() || time.is_indefinite() || time.is_positive_infinity() || time.is_negative_infinity() {
        return None;
    }
    let microseconds = time.as_seconds()? * 1_000_000.0;
    microseconds.is_finite().then(|| microseconds.round() as i64)
}

fn decode_audio(sample: &CMSampleBuffer) -> Option<Vec<f32>> {
    let format = sample.format_description()?;
    if format.audio_is_big_endian() {
        return None;
    }
    let channels = format.audio_channel_count()? as usize;
    let bytes_per_frame = format.audio_bytes_per_frame()? as usize;
    let bytes_per_sample = bytes_per_frame.checked_div(channels)?;
    let bits_per_channel = format.audio_bits_per_channel()?;
    let flags = format.audio_format_flags()?;
    let frames = usize::try_from(sample.num_samples()).ok()?;
    let buffers = sample.audio_buffer_list().ok()?;
    if buffers.num_buffers() == channels && channels > 1 {
        let channel_samples: Vec<Vec<f32>> = buffers
            .iter()
            .map(|buffer| decode_samples(buffer.data(), frames, bytes_per_sample, bits_per_channel, flags))
            .collect::<Option<_>>()?;
        return Some(
            (0..frames)
                .map(|frame| channel_samples.iter().map(|samples| samples[frame]).sum::<f32>() / channels as f32)
                .collect(),
        );
    }
    let buffer = buffers.get(0)?;
    let available_channels = usize::try_from(buffer.number_channels).ok()?.max(1);
    let samples = decode_samples(
        buffer.data(),
        frames.checked_mul(available_channels)?,
        bytes_per_sample,
        bits_per_channel,
        flags,
    )?;
    Some(
        samples
            .chunks_exact(available_channels)
            .map(|frame| frame.iter().sum::<f32>() / available_channels as f32)
            .collect(),
    )
}

fn decode_samples(
    bytes: &[u8],
    samples: usize,
    bytes_per_sample: usize,
    bits_per_channel: u32,
    flags: u32,
) -> Option<Vec<f32>> {
    let required = samples.checked_mul(bytes_per_sample)?;
    if bytes.len() < required {
        return None;
    }
    let is_float = flags & 1 != 0;
    let is_signed_integer = flags & 4 != 0;
    bytes[..required]
        .chunks_exact(bytes_per_sample)
        .map(|sample| match (is_float, is_signed_integer, bytes_per_sample) {
            (true, _, 4) => Some(f32::from_le_bytes(sample.try_into().ok()?)),
            (_, true, 2) => Some(f32::from(i16::from_le_bytes(sample.try_into().ok()?)) / PCM16_SCALE),
            (_, true, 3) => {
                let raw = i32::from_le_bytes([
                    sample[0],
                    sample[1],
                    sample[2],
                    if sample[2] & 0x80 == 0 { 0 } else { 0xff },
                ]);
                Some(raw as f32 / 8_388_608.0)
            }
            (_, true, 4) if bits_per_channel <= 32 => {
                Some(i32::from_le_bytes(sample.try_into().ok()?) as f32 / 2_147_483_648.0)
            }
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // T1: a tap that never works kept being retried although Screen Recording could record instead.
    #[test]
    fn taps_that_stay_unheard_give_way_to_screen_recording() {
        let opener = SystemAudioOpener::default();
        assert!(opener.should_tap(SystemAudioAuthorization::Granted, true));
        opener.unheard_taps.store(UNHEARD_TAP_LIMIT, Ordering::Relaxed);
        assert!(!opener.should_tap(SystemAudioAuthorization::Granted, true));
        assert!(
            opener.should_tap(SystemAudioAuthorization::Granted, false),
            "nothing else can record"
        );
    }
}
