//! Settings › Notifications: a switch per kind of notification, every one on until turned off.

use serde::{Deserialize, Serialize};

use super::keys::{SettingKey, read_object};
use super::patch::Patch;
use super::values::{SettingValues, get_value};
use crate::{Error, Result};

/// The lead times offered for meeting reminders, minutes.
pub const MEETING_LEAD_MINUTES_OPTIONS: [u32; 4] = [1, 2, 5, 10];
const DEFAULT_MEETING_LEAD_MINUTES: u32 = 2;

/// A kind of notification the user can switch off, in the order Settings lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotificationKind {
    MeetingReminders,
    DetectedCalls,
    RecordingReady,
    HexImports,
    ModelDownloads,
    ChatReplies,
    TodoReminders,
    /// A routine's run ended with something to say.
    RoutineResults,
    /// A dictation made outside the app that couldn't be pasted.
    Dictations,
}

impl NotificationKind {
    pub const ALL: [NotificationKind; 9] = [
        NotificationKind::MeetingReminders,
        NotificationKind::DetectedCalls,
        NotificationKind::RecordingReady,
        NotificationKind::HexImports,
        NotificationKind::ModelDownloads,
        NotificationKind::ChatReplies,
        NotificationKind::TodoReminders,
        NotificationKind::RoutineResults,
        NotificationKind::Dictations,
    ];

    /// Its field in `notifications`, and the kind a notice carries (`Notice::kind`).
    pub const fn as_str(self) -> &'static str {
        match self {
            NotificationKind::MeetingReminders => "meetingReminders",
            NotificationKind::DetectedCalls => "detectedCalls",
            NotificationKind::RecordingReady => "recordingReady",
            NotificationKind::HexImports => "hexImports",
            NotificationKind::ModelDownloads => "modelDownloads",
            NotificationKind::ChatReplies => "chatReplies",
            NotificationKind::TodoReminders => "todoReminders",
            NotificationKind::RoutineResults => "routineResults",
            NotificationKind::Dictations => "dictations",
        }
    }
}

/// `notifications` as stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NotificationPrefs {
    pub meeting_reminders: bool,
    pub detected_calls: bool,
    pub recording_ready: bool,
    pub hex_imports: bool,
    pub model_downloads: bool,
    pub chat_replies: bool,
    pub todo_reminders: bool,
    pub routine_results: bool,
    pub dictations: bool,
    pub meeting_lead_minutes: u32,
}

impl Default for NotificationPrefs {
    fn default() -> Self {
        NotificationPrefs {
            meeting_reminders: true,
            detected_calls: true,
            recording_ready: true,
            hex_imports: true,
            model_downloads: true,
            chat_replies: true,
            todo_reminders: true,
            routine_results: true,
            dictations: true,
            meeting_lead_minutes: DEFAULT_MEETING_LEAD_MINUTES,
        }
    }
}

impl NotificationPrefs {
    pub fn is_on(&self, kind: NotificationKind) -> bool {
        match kind {
            NotificationKind::MeetingReminders => self.meeting_reminders,
            NotificationKind::DetectedCalls => self.detected_calls,
            NotificationKind::RecordingReady => self.recording_ready,
            NotificationKind::HexImports => self.hex_imports,
            NotificationKind::ModelDownloads => self.model_downloads,
            NotificationKind::ChatReplies => self.chat_replies,
            NotificationKind::TodoReminders => self.todo_reminders,
            NotificationKind::RoutineResults => self.routine_results,
            NotificationKind::Dictations => self.dictations,
        }
    }

    /// The kinds switched off.
    pub fn list_muted(&self) -> Vec<NotificationKind> {
        NotificationKind::ALL
            .into_iter()
            .filter(|kind| !self.is_on(*kind))
            .collect()
    }
}

/// One change to Settings › Notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationsChange {
    SetKind {
        kind: NotificationKind,
        on: bool,
    },
    /// One of `MEETING_LEAD_MINUTES_OPTIONS`.
    SetMeetingLeadMinutes(u32),
}

impl NotificationsChange {
    pub fn to_patches(self) -> Result<Vec<Patch>> {
        let key = SettingKey::Notifications;
        Ok(match self {
            NotificationsChange::SetKind { kind, on } => vec![Patch::set_at(key, &[kind.as_str()], on)],
            NotificationsChange::SetMeetingLeadMinutes(minutes) => {
                if !MEETING_LEAD_MINUTES_OPTIONS.contains(&minutes) {
                    return Err(Error::InvalidInput(format!(
                        "a meeting reminder's lead time is one of {MEETING_LEAD_MINUTES_OPTIONS:?} minutes, not {minutes}"
                    )));
                }
                vec![Patch::set_at(key, &["meetingLeadMinutes"], minutes)]
            }
        })
    }
}

/// Settings › Notifications from the saved settings; unset or unreadable fields at the old app's defaults.
pub fn read_notification_prefs(settings: &SettingValues) -> NotificationPrefs {
    read_object(get_value(settings, SettingKey::Notifications))
}
