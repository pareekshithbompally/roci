//! What a meeting recorded from a calendar event keeps of the event, as the old app stored it.

use serde::{Deserialize, Serialize};

use crate::integrations::calendar::{CalendarEvent, pick_label};

/// Most of an event's names a run is told: a short list of who is there helps, an all-hands' list misleads.
const MAX_NAMES: usize = 20;

/// A recorded meeting's calendar event, as stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarMeta {
    #[serde(default)]
    pub scheduled_title: Option<String>,
    #[serde(default)]
    pub participants: Vec<MetaParticipant>,
    #[serde(default)]
    pub scheduled_start: Option<String>,
    #[serde(default)]
    pub scheduled_end: Option<String>,
    #[serde(default)]
    pub meeting_url: Option<String>,
}

/// A participant: an object, or (older rows) a bare name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MetaParticipant {
    Person {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        email: Option<String>,
        #[serde(default)]
        status: Option<String>,
        #[serde(default, rename = "isCurrentUser", skip_serializing_if = "Option::is_none")]
        is_current_user: Option<bool>,
    },
    Name(String),
}

impl MetaParticipant {
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Person { name, .. } => name.as_deref(),
            Self::Name(name) => Some(name),
        }
    }

    pub fn email(&self) -> Option<&str> {
        match self {
            Self::Person { email, .. } => email.as_deref(),
            Self::Name(_) => None,
        }
    }

    fn has_declined(&self) -> bool {
        matches!(self, Self::Person { status: Some(status), .. } if status == "declined")
    }

    /// The user, as their calendar marks them.
    pub fn is_user(&self) -> bool {
        matches!(
            self,
            Self::Person {
                is_current_user: Some(true),
                ..
            }
        )
    }

    /// Someone else who hasn't declined.
    pub fn is_coming_guest(&self) -> bool {
        !self.is_user() && !self.has_declined()
    }

    /// The name, else the address; None when both are blank.
    pub fn label(&self) -> Option<&str> {
        pick_label(self.name(), self.email())
    }
}

/// What a recording of `event` keeps about it.
pub fn make_calendar_meta(event: &CalendarEvent) -> CalendarMeta {
    CalendarMeta {
        scheduled_title: Some(event.title.clone()),
        participants: event
            .attendees
            .iter()
            .map(|attendee| MetaParticipant::Person {
                name: attendee.name.clone(),
                email: attendee.email.clone(),
                status: Some(attendee.status.clone()),
                is_current_user: attendee.is_current_user,
            })
            .collect(),
        scheduled_start: Some(event.start_date.clone()),
        scheduled_end: Some(event.end_date.clone()),
        meeting_url: event.meeting_url.clone(),
    }
}

impl CalendarMeta {
    /// Stored text read back; None when missing or not the old app's shape.
    pub fn read(text: Option<&str>) -> Option<Self> {
        serde_json::from_str(text?).ok()
    }

    /// The text a meeting stores.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// The names likely to be said: everyone invited who hasn't declined, by name (an address is never said).
    pub fn list_names(&self) -> Vec<String> {
        self.participants
            .iter()
            .filter(|participant| !participant.has_declined())
            .filter_map(MetaParticipant::name)
            .filter(|name| !name.trim().is_empty() && !name.contains('@'))
            .take(MAX_NAMES)
            .map(str::to_string)
            .collect()
    }

    /// Who else was coming, by name or address (a meeting's banner).
    pub fn list_guest_labels(&self) -> Vec<String> {
        self.participants
            .iter()
            .filter(|guest| guest.is_coming_guest())
            .filter_map(MetaParticipant::label)
            .map(str::to_string)
            .collect()
    }

    /// Each participant's name or address (Spotlight's keywords).
    pub fn list_participant_labels(&self) -> Vec<String> {
        self.participants
            .iter()
            .filter_map(MetaParticipant::label)
            .map(str::to_string)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::calendar::Attendee;

    // T1: what a recording stores of its event reads back the same, and the old app's rows still read.
    #[test]
    fn stored_events_read_back_including_the_old_apps_rows() {
        let attendee = |name: Option<&str>, email: Option<&str>| Attendee {
            name: name.map(str::to_string),
            email: email.map(str::to_string),
            status: "accepted".into(),
            is_organizer: false,
            is_current_user: None,
        };
        let event = CalendarEvent {
            event_id: "e1".into(),
            title: "Standup".into(),
            start_date: "2026-12-07T09:00:00Z".into(),
            end_date: "2026-12-07T09:15:00Z".into(),
            start_ms: 0.0,
            end_ms: 0.0,
            organizer_name: None,
            organizer_email: None,
            attendees: vec![
                attendee(Some("Priya"), Some("priya@example.com")),
                attendee(None, Some("sam@example.com")),
                attendee(Some(" "), None),
            ],
            location: None,
            notes: None,
            url: None,
            calendar_name: "Work".into(),
            calendar_color: None,
            is_all_day: false,
            is_cancelled: false,
            is_free: false,
            meeting_url: Some("https://meet.example.com/x".into()),
            meeting_provider: None,
        };
        let meta = make_calendar_meta(&event);
        assert_eq!(CalendarMeta::read(Some(&meta.to_json())), Some(meta.clone()));
        assert_eq!(meta.list_participant_labels(), ["Priya", "sam@example.com"]);

        let old = CalendarMeta::read(Some(
            r#"{"scheduledTitle":"Sync","participants":["Ana",{"email":"bo@x.io"}]}"#,
        ));
        assert_eq!(old.unwrap().list_participant_labels(), ["Ana", "bo@x.io"]);
        assert_eq!(CalendarMeta::read(Some("not json")), None);
        assert_eq!(CalendarMeta::read(None), None);
    }
}
