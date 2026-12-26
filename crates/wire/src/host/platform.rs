//! From the backend's platform types to the wire's, and back.

use roci_ai::providers::apple_on_device as apple_model;
use roci_core::integrations::calendar;
use roci_core::integrations::notifications;
use roci_core::transcription as core_transcription;
use roci_core::transcription::apple as apple_speech;

use super::*;
use crate::*;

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

impl From<apple_model::AppleChatRequest> for AppleChatRequest {
    fn from(request: apple_model::AppleChatRequest) -> Self {
        Self {
            instructions: request.instructions,
            turns: convert_all(request.turns),
        }
    }
}

impl From<apple_model::AppleTurn> for AppleTurn {
    fn from(turn: apple_model::AppleTurn) -> Self {
        Self {
            role: turn.role.into(),
            text: turn.text,
        }
    }
}

impl From<apple_model::AppleRole> for AppleRole {
    fn from(role: apple_model::AppleRole) -> Self {
        match role {
            apple_model::AppleRole::User => Self::User,
            apple_model::AppleRole::Assistant => Self::Assistant,
        }
    }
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

impl From<Timed> for core_transcription::Timed {
    fn from(timed: Timed) -> Self {
        Self {
            segments: convert_all(timed.segments),
            words: convert_all(timed.words),
        }
    }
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

impl From<LiveText> for core_transcription::LiveText {
    fn from(text: LiveText) -> Self {
        Self {
            committed: text.committed,
            tentative: text.tentative,
        }
    }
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

impl From<PermissionAnswer> for notifications::PermissionAnswer {
    fn from(answer: PermissionAnswer) -> Self {
        Self {
            status: answer.status.into(),
            error: answer.error,
        }
    }
}

impl From<notifications::Action> for NotificationAction {
    fn from(action: notifications::Action) -> Self {
        Self {
            id: action.id,
            title: action.title,
        }
    }
}

impl From<notifications::Category> for NotificationCategory {
    fn from(category: notifications::Category) -> Self {
        Self {
            id: category.id,
            actions: convert_all(category.actions),
        }
    }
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

impl From<NotificationResponse> for notifications::Response {
    fn from(response: NotificationResponse) -> Self {
        Self {
            id: response.id,
            action: response.action,
            user_info: response.user_info,
        }
    }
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
