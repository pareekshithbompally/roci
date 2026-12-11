//! Microphone and System Audio (or Screen) Recording consent, as a recording needs it. Reading never prompts; the
//! prompts themselves are the Mac app's.

#[cfg(target_os = "ios")]
mod ios;
#[cfg(target_os = "macos")]
pub(crate) mod macos;

/// This OS's consent backend: TCC on the Mac, AVAudioApplication on iPhone and iPad.
#[cfg(target_os = "ios")]
use ios as system;
#[cfg(target_os = "macos")]
use macos as system;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionState {
    Ready,
    /// macOS has not asked yet; asking shows its own prompt.
    NeedsRequest,
    /// Refused before: only System Settings can turn it on.
    NeedsSettings,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    Microphone,
    /// System Audio Recording for the process tap; Screen Recording also counts, for the fallback.
    SystemAudio,
}

impl PermissionKind {
    /// What a recording needs, in the order the checklist shows them.
    #[cfg(not(target_os = "ios"))]
    pub const ALL: [Self; 2] = [Self::Microphone, Self::SystemAudio];
    /// iPhone and iPad record the microphone only.
    #[cfg(target_os = "ios")]
    pub const ALL: [Self; 1] = [Self::Microphone];
}

/// One checklist row: a permission and how it stands now.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct PermissionRow {
    pub kind: PermissionKind,
    pub state: PermissionState,
}

/// How `kind` stands now. Never prompts.
pub fn get_permission_state(kind: PermissionKind) -> PermissionState {
    system::get_permission_state(kind)
}

/// Asks for `kind` if it was never decided and waits for the answer; how it stands then. Blocks: call off the runtime.
#[cfg(target_os = "macos")]
pub fn request_permission(kind: PermissionKind) -> PermissionState {
    macos::request_permission(kind)
}

/// No ask on this OS from here: how `kind` stands.
#[cfg(not(target_os = "macos"))]
pub fn request_permission(kind: PermissionKind) -> PermissionState {
    get_permission_state(kind)
}

/// The first of `needs` that isn't ready as `read` tells it (`get_permission_state`, or a test's), in checklist order,
/// and how it stands.
pub fn find_missing_permission(
    needs: &[PermissionKind],
    read: impl Fn(PermissionKind) -> PermissionState,
) -> Option<PermissionRow> {
    PermissionKind::ALL
        .into_iter()
        .filter(|kind| needs.contains(kind))
        .map(|kind| PermissionRow {
            kind,
            state: read(kind),
        })
        .find(|row| row.state != PermissionState::Ready)
}

/// Whether system audio uses the display-independent process tap (System Audio Recording granted, or unknowable).
#[cfg(target_os = "macos")]
pub fn is_system_audio_ready() -> bool {
    macos::is_system_audio_ready()
}

/// No consent backend on this OS: nothing can be recorded, so every permission needs Settings.
#[cfg(not(any(target_os = "macos", target_os = "ios")))]
mod system {
    use super::{PermissionKind, PermissionState};

    pub(super) fn get_permission_state(_kind: PermissionKind) -> PermissionState {
        PermissionState::NeedsSettings
    }
}
