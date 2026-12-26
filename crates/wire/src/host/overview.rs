//! From the backend's overview types to the wire's, and back.

use roci_core::knowledge;

use super::*;
use crate::*;

impl From<roci_api::Overview> for Overview {
    fn from(overview: roci_api::Overview) -> Self {
        let lists = overview.lists;
        Self {
            to_approve: convert_all(overview.to_approve),
            new_results: convert_all(overview.new_results),
            late: convert_all(lists.late),
            due_today: convert_all(lists.due_today),
            failed: convert_all(lists.failed),
            waiting: convert_all(lists.waiting),
            discussed: convert_all(lists.discussed),
            needs_you: overview.needs_you,
            calendar: overview.calendar.into(),
            next: overview.next.map(Into::into),
            later_today: convert_all(overview.later_today),
            this_week: convert_all(overview.this_week),
            next_change_at: overview.next_change_at,
        }
    }
}

impl From<roci_api::CalendarReach> for CalendarReach {
    fn from(reach: roci_api::CalendarReach) -> Self {
        match reach {
            roci_api::CalendarReach::Shown => Self::Shown,
            roci_api::CalendarReach::Off => Self::Off,
            roci_api::CalendarReach::Unread => Self::Unread,
        }
    }
}

impl From<knowledge::WaitingOn> for WaitingOn {
    fn from(waiting: knowledge::WaitingOn) -> Self {
        Self {
            owner: waiting.owner,
            entity_id: waiting.entity_id.map(|id| id.0),
            todos: convert_all(waiting.todos),
        }
    }
}

impl From<roci_api::NextUp> for NextUp {
    fn from(next: roci_api::NextUp) -> Self {
        Self {
            meeting: next.meeting.into(),
            is_today: next.is_today,
            briefs: convert_all(next.briefs),
        }
    }
}
