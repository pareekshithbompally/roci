//! iPhone and iPad: microphone consent through AVAudioApplication; iOS has no system-audio recording. Asking is the app's.

use objc2_avf_audio::{AVAudioApplication, AVAudioApplicationRecordPermission};

use super::{PermissionKind, PermissionState};

/// How `kind` stands now; never prompts.
pub(super) fn get_permission_state(kind: PermissionKind) -> PermissionState {
    match kind {
        PermissionKind::Microphone => get_microphone_state(),
        PermissionKind::SystemAudio => PermissionState::NeedsSettings,
    }
}

fn get_microphone_state() -> PermissionState {
    // SAFETY: the shared application object; reading the permission is documented as thread-safe.
    let permission = unsafe { AVAudioApplication::sharedInstance().recordPermission() };
    match permission {
        AVAudioApplicationRecordPermission::Granted => PermissionState::Ready,
        AVAudioApplicationRecordPermission::Undetermined => PermissionState::NeedsRequest,
        _ => PermissionState::NeedsSettings,
    }
}
