//! What crosses to and from the Apple frameworks the Mac app implements.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Why Apple Intelligence can or can't run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum AppleAvailability {
    Available,
    DeviceNotEligible,
    AppleIntelligenceOff,
    ModelNotReady,
    UnsupportedSystem,
    Unknown,
}

/// A chat for the on-device model: instructions, then turns ending with the user's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AppleChatRequest {
    pub instructions: String,
    pub turns: Vec<AppleTurn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct AppleTurn {
    pub role: AppleRole,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum AppleRole {
    User,
    Assistant,
}

/// Whether Apple speech can run for a language.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct AppleSpeechStatus {
    pub available: bool,
    /// authorized · denied · not_determined · restricted
    pub authorization: String,
    /// The language's model is downloaded.
    pub installed: bool,
    /// The languages Apple speech transcribes on this device (BCP 47).
    pub languages: Vec<String>,
}

/// What speech-to-text heard: timed segments, and words when the analyzer gives them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct Timed {
    pub segments: Vec<TimedText>,
    pub words: Vec<TimedText>,
}

/// One timed piece of text, in seconds from the start of the audio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct TimedText {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// A live stream's text so far: what's settled, then what's still being revised.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct LiveText {
    pub committed: String,
    pub tentative: String,
}

/// Whether the app may post notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
pub enum NotificationStatus {
    Authorized,
    Denied,
    NotDetermined,
    /// No app bundle: nothing posts.
    Unsupported,
}

/// The permission prompt's outcome: the status, and the error the system gave with it (only logged).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct PermissionAnswer {
    pub status: NotificationStatus,
    pub error: Option<String>,
}

/// One button on a notification (`core::integrations::notifications::Action`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NotificationAction {
    pub id: String,
    pub title: String,
}

/// A set of buttons, referenced by `Notice.category` (`core::integrations::notifications::Category`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NotificationCategory {
    pub id: String,
    pub actions: Vec<NotificationAction>,
}

/// A notification. Reusing an id replaces the earlier one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Notice {
    pub id: String,
    pub title: String,
    pub body: String,
    pub category: Option<String>,
    pub user_info: HashMap<String, String>,
    /// The user-facing kind (a Settings › Notifications switch); None is never muted.
    pub kind: Option<String>,
    /// Not shown while the app is in front.
    pub quiet_in_front: bool,
}

/// What the user did with a notification: an action id, `open` or `dismiss`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct NotificationResponse {
    pub id: String,
    pub action: String,
    pub user_info: HashMap<String, String>,
}

/// A calendar event from EventKit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct CalendarEvent {
    pub event_id: String,
    pub title: String,
    pub start_date: String,
    pub end_date: String,
    /// Wall-clock milliseconds, for schedulers.
    pub start_ms: f64,
    pub end_ms: f64,
    pub organizer_name: Option<String>,
    pub organizer_email: Option<String>,
    pub attendees: Vec<Attendee>,
    pub location: Option<String>,
    pub notes: Option<String>,
    pub url: Option<String>,
    pub calendar_name: String,
    /// The calendar's own colour as `#rrggbb`.
    pub calendar_color: Option<String>,
    pub is_all_day: bool,
    pub is_cancelled: bool,
    /// Shown as free time.
    pub is_free: bool,
    /// The video call link, filled in Rust after reading.
    pub meeting_url: Option<String>,
    /// The call service behind `meeting_url`.
    pub meeting_provider: Option<String>,
}

/// A meeting participant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
pub struct Attendee {
    pub name: Option<String>,
    pub email: Option<String>,
    pub status: String,
    pub is_organizer: bool,
    pub is_current_user: Option<bool>,
}
