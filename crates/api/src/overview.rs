//! The Agenda's Overview: core's lists, the week's meetings in their sections, and who the next one is with.

use roci_core::integrations::calendar::read_local_days;
use roci_core::knowledge::{self, PersonBrief};
use roci_core::meetings::reminder_schedule::is_meeting;
use roci_core::routines::runs::{Run, list_new_results};

use crate::{ApiResult, Backend, UpcomingEvent};

/// Days of the calendar read, today first.
const WEEK_DAYS: i64 = 7;
/// How far back the meetings whose names count as discussed reach.
const DISCUSSED_DAYS: i64 = 7;
const DAY_MS: i64 = 86_400_000;

/// What the Overview shows, every rule applied, so the app only lays it out.
#[derive(Debug)]
pub struct Overview {
    pub lists: knowledge::Overview,
    /// The routines' results with something to approve, newest first.
    pub to_approve: Vec<Run>,
    /// The other results not opened yet, newest first.
    pub new_results: Vec<Run>,
    /// Late to-dos, meetings that failed and results with something to approve: the sidebar's count.
    pub needs_you: u32,
    pub calendar: CalendarReach,
    /// The next meeting that hasn't ended, and who it is with.
    pub next: Option<NextUp>,
    /// Today's meetings after the next one.
    pub later_today: Vec<UpcomingEvent>,
    /// The meetings from tomorrow to the week's end, soonest first.
    pub this_week: Vec<UpcomingEvent>,
    /// When a meeting's offer opens or closes, or one ends: read the Overview again then.
    pub next_change_at: Option<i64>,
}

/// Whether the week's meetings could be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarReach {
    Shown,
    /// The Calendar integration is off.
    Off,
    /// The calendar couldn't be read; the Calendar tab says why.
    Unread,
}

/// The next meeting and the people Roci knows in it.
#[derive(Debug)]
pub struct NextUp {
    pub meeting: UpcomingEvent,
    /// It starts today, or is under way.
    pub is_today: bool,
    pub briefs: Vec<PersonBrief>,
}

impl Backend {
    /// The Overview for today and the week ahead on this Mac's clock.
    pub async fn get_overview(&self) -> ApiResult<Overview> {
        let days = read_local_days(WEEK_DAYS)?;
        let since = roci_core::now_ms() - DISCUSSED_DAYS * DAY_MS;
        let (lists, results) = self
            .store()
            .read_blocking(move |conn| Ok((knowledge::read_overview(conn, since)?, list_new_results(conn)?)))
            .await?;
        let (to_approve, new_results): (Vec<_>, Vec<_>) = results.into_iter().partition(|run| run.waiting > 0);
        let needs_you = u32::try_from(lists.late.len() + lists.failed.len() + to_approve.len()).unwrap_or(u32::MAX);
        let (calendar, week) = match self.list_upcoming(days.today, days.end).await {
            Ok(week) if week.enabled => (CalendarReach::Shown, week),
            Ok(week) => (CalendarReach::Off, week),
            Err(error) => {
                tracing::warn!("the Overview couldn't read the calendar: {}", error.message);
                (CalendarReach::Unread, Default::default())
            }
        };
        let now = roci_core::now_ms() as f64;
        let mut meetings = week
            .events
            .into_iter()
            .filter(|upcoming| is_meeting(&upcoming.event) && upcoming.event.end_ms > now);
        let is_today = |upcoming: &UpcomingEvent| (upcoming.event.start_ms as i64) < days.tomorrow;
        let next = meetings.next();
        let (later_today, this_week): (Vec<_>, Vec<_>) = meetings.partition(is_today);
        let next = match next {
            Some(meeting) => Some(NextUp {
                briefs: self.prepare_meeting(meeting.event.clone()).await?,
                is_today: is_today(&meeting),
                meeting,
            }),
            None => None,
        };
        Ok(Overview {
            lists,
            to_approve,
            new_results,
            needs_you,
            calendar,
            next,
            later_today,
            this_week,
            next_change_at: week.next_change_at,
        })
    }
}
