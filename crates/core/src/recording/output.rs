//! What the Mac is playing through: whether anything plays now, and word of it changing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2_core_audio::{
    AudioObjectID, kAudioDevicePropertyDeviceIsRunningSomewhere, kAudioDevicePropertyNominalSampleRate,
    kAudioDevicePropertyStreams, kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyDevices,
    kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyScopeOutput, kAudioProcessPropertyIsRunningOutput,
};

use super::core_audio::{
    PropertyListener, SYSTEM_OBJECT, find_own_audio_object, list_audio_processes, read_property_value,
    read_property_vec, read_property_vec_in,
};
use crate::Result;

/// Whether another app is playing now: a process runs output and a device runs it. Unreadable counts as quiet.
pub(super) fn is_output_playing() -> bool {
    match (is_other_process_playing(), is_output_device_running()) {
        (Ok(process), Ok(device)) => process && device,
        (Ok(playing), Err(_)) | (Err(_), Ok(playing)) => playing,
        (Err(_), Err(_)) => false,
    }
}

fn is_other_process_playing() -> Result<bool> {
    let own = find_own_audio_object();
    Ok(list_audio_processes()?.into_iter().any(|process| {
        Some(process) != own
            && read_property_value::<u32>(process, kAudioProcessPropertyIsRunningOutput).is_ok_and(|on| on != 0)
    }))
}

fn is_output_device_running() -> Result<bool> {
    let devices = read_property_vec::<AudioObjectID>(SYSTEM_OBJECT, kAudioHardwarePropertyDevices)?;
    Ok(devices.into_iter().any(|device| {
        read_property_value::<u32>(device, kAudioDevicePropertyDeviceIsRunningSomewhere).is_ok_and(|on| on != 0)
            && has_output(device)
    }))
}

fn has_output(device: AudioObjectID) -> bool {
    read_property_vec_in::<AudioObjectID>(device, kAudioDevicePropertyStreams, kAudioObjectPropertyScopeOutput)
        .is_ok_and(|streams| !streams.is_empty())
}

/// A change noted on Core Audio's thread and taken once by the capture thread.
#[derive(Clone, Default)]
struct Flag(Arc<AtomicBool>);

impl Flag {
    fn raise(&self) {
        self.0.store(true, Ordering::Release);
    }

    fn take(&self) -> bool {
        self.0.swap(false, Ordering::AcqRel)
    }
}

/// Listens to the default output: which device it is, its sample rate, and playback starting or stopping.
pub(super) struct OutputWatch {
    route: Flag,
    playback: Flag,
    _system: Vec<PropertyListener>,
    device: Vec<PropertyListener>,
}

impl OutputWatch {
    pub(super) fn start() -> Self {
        let (route, playback) = (Flag::default(), Flag::default());
        let system = [
            (kAudioHardwarePropertyDefaultOutputDevice, &route),
            (kAudioHardwarePropertyProcessObjectList, &playback),
        ]
        .into_iter()
        .filter_map(|(selector, flag)| start_listener(SYSTEM_OBJECT, selector, flag))
        .collect();
        let mut watch = Self {
            route,
            playback,
            _system: system,
            device: Vec::new(),
        };
        watch.follow_default_device();
        watch
    }

    /// Moves the device listeners to the default output of now.
    pub(super) fn follow_default_device(&mut self) {
        self.device.clear();
        let device =
            match read_property_value::<AudioObjectID>(SYSTEM_OBJECT, kAudioHardwarePropertyDefaultOutputDevice) {
                Ok(device) if device != 0 => device,
                _ => return,
            };
        self.device = [
            (kAudioDevicePropertyNominalSampleRate, &self.route),
            (kAudioDevicePropertyDeviceIsRunningSomewhere, &self.playback),
        ]
        .into_iter()
        .filter_map(|(selector, flag)| start_listener(device, selector, flag))
        .collect();
    }

    /// Whether the default output or its sample rate changed since last asked.
    pub(super) fn take_route_change(&self) -> bool {
        self.route.take()
    }

    /// Whether playback may have started or stopped since last asked.
    pub(super) fn take_playback_change(&self) -> bool {
        self.playback.take()
    }
}

fn start_listener(object: AudioObjectID, selector: u32, flag: &Flag) -> Option<PropertyListener> {
    let flag = flag.clone();
    PropertyListener::start(object, selector, move || flag.raise())
        .inspect_err(|error| tracing::warn!(%error, "could not watch the audio output"))
        .ok()
}
