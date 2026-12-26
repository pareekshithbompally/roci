//! From the backend's calendar types to the wire's, and back.

use roci_api::types::RecordAction as Action;

use super::*;
use crate::*;

impl From<Action> for RecordAction {
    fn from(action: Action) -> Self {
        match action {
            Action::Record => Self::Record,
            Action::JoinAndRecord => Self::JoinAndRecord,
        }
    }
}

impl From<roci_api::UpcomingEvent> for UpcomingEvent {
    fn from(upcoming: roci_api::UpcomingEvent) -> Self {
        Self {
            event: upcoming.event.into(),
            occurrence_key: upcoming.occurrence_key,
            meeting_id: upcoming.meeting_id,
            invitees: upcoming.invitees,
            more_invitees: upcoming.more_invitees,
            notes: upcoming.notes,
            action: upcoming.action.map(Into::into),
        }
    }
}

impl From<roci_api::UpcomingWeek> for UpcomingWeek {
    fn from(week: roci_api::UpcomingWeek) -> Self {
        Self {
            enabled: week.enabled,
            events: convert_all(week.events),
            next_change_at: week.next_change_at,
        }
    }
}
