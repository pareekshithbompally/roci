//! The Mac's consent reads (the microphone through AVCaptureDevice, System Audio Recording through TCC, Screen Recording
//! through CoreGraphics), none of which prompts, and System Audio Recording's ask.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use objc2::msg_send;
use objc2::runtime::AnyClass;
use objc2_core_foundation::CFString;
use objc2_foundation::NSString;

use super::{PermissionKind, PermissionState};

/// How `kind` stands now. Never prompts.
pub(super) fn get_permission_state(kind: PermissionKind) -> PermissionState {
    match kind {
        PermissionKind::Microphone => get_microphone_state(),
        PermissionKind::SystemAudio => get_system_audio_state(),
    }
}

fn get_system_audio_state() -> PermissionState {
    if is_system_audio_permitted() {
        return PermissionState::Ready;
    }
    match get_system_audio_authorization() {
        // Never asked: asked first (onboarding, or the first Record), as every permission is.
        SystemAudioAuthorization::NotDetermined => PermissionState::NeedsRequest,
        _ => PermissionState::NeedsSettings,
    }
}

/// How long an ask waits for the person's answer to macOS's prompt, and how often it looks.
const ANSWER_WAIT: Duration = Duration::from_secs(60);
const ANSWER_POLL: Duration = Duration::from_millis(250);

/// Asks for `kind` when it was never decided, waits for the answer, and says how it stands. The microphone is asked by
/// the app (AVCaptureDevice), so here it is only read.
pub(super) fn request_permission(kind: PermissionKind) -> PermissionState {
    if kind == PermissionKind::SystemAudio
        && get_system_audio_authorization() == SystemAudioAuthorization::NotDetermined
    {
        super::super::system_audio::request_system_audio();
        let deadline = Instant::now() + ANSWER_WAIT;
        while get_system_audio_authorization() == SystemAudioAuthorization::NotDetermined && Instant::now() < deadline {
            std::thread::sleep(ANSWER_POLL);
        }
    }
    get_permission_state(kind)
}

// MARK: Microphone

fn get_microphone_state() -> PermissionState {
    let Some(class) = AnyClass::get(c"AVCaptureDevice") else {
        return PermissionState::NeedsRequest;
    };
    // SAFETY: a class method taking the AVMediaTypeAudio constant and returning an NSInteger.
    let status: isize = unsafe { msg_send![class, authorizationStatusForMediaType: &*AVMediaTypeAudio] };
    map_microphone_authorization(status)
}

const fn map_microphone_authorization(status: isize) -> PermissionState {
    match status {
        0 => PermissionState::NeedsRequest,
        3 => PermissionState::Ready,
        _ => PermissionState::NeedsSettings,
    }
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeAudio: *const NSString;
}

// MARK: Screen and system audio

unsafe extern "C" {
    fn CGPreflightScreenCaptureAccess() -> bool;
}

/// Whether macOS allows Screen & System Audio Recording, which capture needs for remote audio.
pub(crate) fn is_screen_recording_permitted() -> bool {
    // SAFETY: A CoreGraphics query without arguments or side effects.
    unsafe { CGPreflightScreenCaptureAccess() }
}

/// Whether capture can hear others: System Audio Recording (process tap) or Screen Recording (fallback).
pub(crate) fn is_system_audio_permitted() -> bool {
    is_system_audio_ready() || is_screen_recording_permitted()
}

/// Whether system audio uses the display-independent process tap.
pub(crate) fn is_system_audio_ready() -> bool {
    matches!(
        get_system_audio_authorization(),
        SystemAudioAuthorization::Granted | SystemAudioAuthorization::Unknown
    )
}

/// System Audio Recording consent (TCC `kTCCServiceAudioCapture`); Screen Recording does not imply it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SystemAudioAuthorization {
    Granted,
    Denied,
    NotDetermined,
    /// The private TCC query is unavailable; try the tap and let macOS ask.
    Unknown,
}

type TccPreflight = unsafe extern "C" fn(*const c_void, *const c_void) -> i32;

struct Tcc {
    preflight: TccPreflight,
}

/// TCC's preflight (reading only; asking is the capture tap's). Its request symbol is checked, as before.
fn load_tcc() -> Option<&'static Tcc> {
    static TCC: OnceLock<Option<Tcc>> = OnceLock::new();
    TCC.get_or_init(|| {
        // SAFETY: dlopen/dlsym of a system framework; symbols are checked.
        unsafe {
            let handle = libc::dlopen(
                c"/System/Library/PrivateFrameworks/TCC.framework/Versions/A/TCC".as_ptr(),
                libc::RTLD_NOW,
            );
            if handle.is_null() {
                return None;
            }
            let preflight = libc::dlsym(handle, c"TCCAccessPreflight".as_ptr());
            let request = libc::dlsym(handle, c"TCCAccessRequest".as_ptr());
            if preflight.is_null() || request.is_null() {
                return None;
            }
            Some(Tcc {
                preflight: std::mem::transmute::<*mut c_void, TccPreflight>(preflight),
            })
        }
    })
    .as_ref()
}

fn audio_capture_service() -> objc2_core_foundation::CFRetained<CFString> {
    CFString::from_static_str("kTCCServiceAudioCapture")
}

pub fn get_system_audio_authorization() -> SystemAudioAuthorization {
    let Some(tcc) = load_tcc() else {
        return SystemAudioAuthorization::Unknown;
    };
    let service = audio_capture_service();
    // SAFETY: A CFString service name and no options.
    let result = unsafe { (tcc.preflight)((&*service as *const CFString).cast(), std::ptr::null()) };
    match result {
        0 => SystemAudioAuthorization::Granted,
        1 => SystemAudioAuthorization::Denied,
        _ => SystemAudioAuthorization::NotDetermined,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denied_microphone_permission_requires_system_settings() {
        assert_eq!(map_microphone_authorization(0), PermissionState::NeedsRequest);
        assert_eq!(map_microphone_authorization(2), PermissionState::NeedsSettings);
        assert_eq!(map_microphone_authorization(3), PermissionState::Ready);
    }
}
