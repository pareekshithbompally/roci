//! What crosses to and from the Apple frameworks the Mac app implements (docs/adr/0002): Apple's on-device model and
//! speech, notifications and the calendar.

use std::collections::HashMap;

use roci_ai::providers::apple_on_device as apple_model;
use roci_core::integrations::{calendar, notifications};
use roci_core::transcription::{self as core_transcription, apple as apple_speech};

use super::convert_all;

/// Why Apple Intelligence can or can't run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AppleAvailability {
    Available,
    DeviceNotEligible,
    AppleIntelligenceOff,
    ModelNotReady,
    UnsupportedSystem,
    Unknown,
}

impl From<AppleAvailability> for apple_model::AppleAvailability {
    fn from(availability: AppleAvailability) -> Self {
        match availability {
            AppleAvailability::Available => Self::Available,
            AppleAvailability::DeviceNotEligible => Self::DeviceNotEligible,
            AppleAvailability::AppleIntelligenceOff => Self::AppleIntelligenceOff,
            AppleAvailability::ModelNotReady => Self::ModelNotReady,
            AppleAvailability::UnsupportedSystem => Self::UnsupportedSystem,
            AppleAvailability::Unknown => Self::Unknown,
        }
    }
}

impl From<apple_model::AppleAvailability> for AppleAvailability {
    fn from(availability: apple_model::AppleAvailability) -> Self {
        use apple_model::AppleAvailability as A;
        match availability {
            A::Available => Self::Available,
            A::DeviceNotEligible => Self::DeviceNotEligible,
            A::AppleIntelligenceOff => Self::AppleIntelligenceOff,
            A::ModelNotReady => Self::ModelNotReady,
            A::UnsupportedSystem => Self::UnsupportedSystem,
            A::Unknown => Self::Unknown,
        }
    }
}

/// A chat for the on-device model: instructions, then turns ending with the user's.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AppleChatRequest {
    pub instructions: String,
    pub turns: Vec<AppleTurn>,
}

impl From<apple_model::AppleChatRequest> for AppleChatRequest {
    fn from(request: apple_model::AppleChatRequest) -> Self {
        Self {
            instructions: request.instructions,
            turns: convert_all(request.turns),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AppleTurn {
    pub role: AppleRole,
    pub text: String,
}

impl From<apple_model::AppleTurn> for AppleTurn {
    fn from(turn: apple_model::AppleTurn) -> Self {
        Self {
            role: turn.role.into(),
            text: turn.text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AppleRole {
    User,
    Assistant,
}

impl From<apple_model::AppleRole> for AppleRole {
    fn from(role: apple_model::AppleRole) -> Self {
        match role {
            apple_model::AppleRole::User => Self::User,
            apple_model::AppleRole::Assistant => Self::Assistant,
        }
    }
}

/// Whether Apple speech can run for a language.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct AppleSpeechStatus {
    pub available: bool,
    /// authorized · denied · not_determined · restricted
    pub authorization: String,
    /// The language's model is downloaded.
    pub installed: bool,
    /// The languages Apple speech transcribes on this device (BCP 47).
    pub languages: Vec<String>,
}

impl From<apple_speech::AppleSpeechStatus> for AppleSpeechStatus {
    fn from(status: apple_speech::AppleSpeechStatus) -> Self {
        Self {
            available: status.available,
            authorization: status.authorization,
            installed: status.installed,
            languages: status.languages,
        }
    }
}

impl From<AppleSpeechStatus> for apple_speech::AppleSpeechStatus {
    fn from(status: AppleSpeechStatus) -> Self {
        Self {
            available: status.available,
            authorization: status.authorization,
            installed: status.installed,
            languages: status.languages,
        }
    }
}

/// What speech-to-text heard: timed segments, and words when the analyzer gives them.
#[derive(Debug, Clone, Default, PartialEq, uniffi::Record)]
pub struct Timed {
    pub segments: Vec<TimedText>,
    pub words: Vec<TimedText>,
}

impl From<Timed> for core_transcription::Timed {
    fn from(timed: Timed) -> Self {
        Self {
            segments: convert_all(timed.segments),
            words: convert_all(timed.words),
        }
    }
}

/// One timed piece of text, in seconds from the start of the audio.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct TimedText {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

impl From<TimedText> for core_transcription::TimedText {
    fn from(text: TimedText) -> Self {
        Self {
            text: text.text,
            start: text.start,
            end: text.end,
        }
    }
}

/// A live stream's text so far: what's settled, then what's still being revised.
#[derive(Debug, Clone, Default, PartialEq, uniffi::Record)]
pub struct LiveText {
    pub committed: String,
    pub tentative: String,
}

impl From<LiveText> for core_transcription::LiveText {
    fn from(text: LiveText) -> Self {
        Self {
            committed: text.committed,
            tentative: text.tentative,
        }
    }
}

/// Whether the app may post notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum NotificationStatus {
    Authorized,
    Denied,
    NotDetermined,
    /// No app bundle: nothing posts.
    Unsupported,
}

impl From<NotificationStatus> for notifications::NotificationStatus {
    fn from(status: NotificationStatus) -> Self {
        match status {
            NotificationStatus::Authorized => Self::Authorized,
            NotificationStatus::Denied => Self::Denied,
            NotificationStatus::NotDetermined => Self::NotDetermined,
            NotificationStatus::Unsupported => Self::Unsupported,
        }
    }
}

impl From<notifications::NotificationStatus> for NotificationStatus {
    fn from(status: notifications::NotificationStatus) -> Self {
        match status {
            notifications::NotificationStatus::Authorized => Self::Authorized,
            notifications::NotificationStatus::Denied => Self::Denied,
            notifications::NotificationStatus::NotDetermined => Self::NotDetermined,
            notifications::NotificationStatus::Unsupported => Self::Unsupported,
        }
    }
}

/// The permission prompt's outcome: the status, and the error the system gave with it (only logged).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PermissionAnswer {
    pub status: NotificationStatus,
    pub error: Option<String>,
}

impl From<PermissionAnswer> for notifications::PermissionAnswer {
    fn from(answer: PermissionAnswer) -> Self {
        Self {
            status: answer.status.into(),
            error: answer.error,
        }
    }
}

/// One button on a notification (`core::integrations::notifications::Action`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NotificationAction {
    pub id: String,
    pub title: String,
}

impl From<notifications::Action> for NotificationAction {
    fn from(action: notifications::Action) -> Self {
        Self {
            id: action.id,
            title: action.title,
        }
    }
}

/// A set of buttons, referenced by `Notice.category` (`core::integrations::notifications::Category`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NotificationCategory {
    pub id: String,
    pub actions: Vec<NotificationAction>,
}

impl From<notifications::Category> for NotificationCategory {
    fn from(category: notifications::Category) -> Self {
        Self {
            id: category.id,
            actions: convert_all(category.actions),
        }
    }
}

/// A notification. Reusing an id replaces the earlier one.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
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

impl From<notifications::Notice> for Notice {
    fn from(notice: notifications::Notice) -> Self {
        Self {
            id: notice.id,
            title: notice.title,
            body: notice.body,
            category: notice.category,
            user_info: notice.user_info,
            kind: notice.kind,
            quiet_in_front: notice.quiet_in_front,
        }
    }
}

/// What the user did with a notification: an action id, `open` (clicked the banner) or `dismiss`
/// (`core::integrations::notifications::Response`).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct NotificationResponse {
    pub id: String,
    pub action: String,
    pub user_info: HashMap<String, String>,
}

impl From<NotificationResponse> for notifications::Response {
    fn from(response: NotificationResponse) -> Self {
        Self {
            id: response.id,
            action: response.action,
            user_info: response.user_info,
        }
    }
}

/// A calendar event from EventKit.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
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

impl From<calendar::CalendarEvent> for CalendarEvent {
    fn from(event: calendar::CalendarEvent) -> Self {
        Self {
            event_id: event.event_id,
            title: event.title,
            start_date: event.start_date,
            end_date: event.end_date,
            start_ms: event.start_ms,
            end_ms: event.end_ms,
            organizer_name: event.organizer_name,
            organizer_email: event.organizer_email,
            attendees: convert_all(event.attendees),
            location: event.location,
            notes: event.notes,
            url: event.url,
            calendar_name: event.calendar_name,
            calendar_color: event.calendar_color,
            is_all_day: event.is_all_day,
            is_cancelled: event.is_cancelled,
            is_free: event.is_free,
            meeting_url: event.meeting_url,
            meeting_provider: event.meeting_provider,
        }
    }
}

impl From<CalendarEvent> for calendar::CalendarEvent {
    fn from(event: CalendarEvent) -> Self {
        Self {
            event_id: event.event_id,
            title: event.title,
            start_date: event.start_date,
            end_date: event.end_date,
            start_ms: event.start_ms,
            end_ms: event.end_ms,
            organizer_name: event.organizer_name,
            organizer_email: event.organizer_email,
            attendees: convert_all(event.attendees),
            location: event.location,
            notes: event.notes,
            url: event.url,
            calendar_name: event.calendar_name,
            calendar_color: event.calendar_color,
            is_all_day: event.is_all_day,
            is_cancelled: event.is_cancelled,
            is_free: event.is_free,
            meeting_url: event.meeting_url,
            meeting_provider: event.meeting_provider,
        }
    }
}

/// A meeting participant.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct Attendee {
    pub name: Option<String>,
    pub email: Option<String>,
    pub status: String,
    pub is_organizer: bool,
    pub is_current_user: Option<bool>,
}

impl From<calendar::Attendee> for Attendee {
    fn from(attendee: calendar::Attendee) -> Self {
        Self {
            name: attendee.name,
            email: attendee.email,
            status: attendee.status,
            is_organizer: attendee.is_organizer,
            is_current_user: attendee.is_current_user,
        }
    }
}

impl From<Attendee> for calendar::Attendee {
    fn from(attendee: Attendee) -> Self {
        Self {
            name: attendee.name,
            email: attendee.email,
            status: attendee.status,
            is_organizer: attendee.is_organizer,
            is_current_user: attendee.is_current_user,
        }
    }
}
