//! A to-do's due date, stored one way: `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`, local (docs/plans/todos.md).

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

/// When a to-do is due: its day, and its time when one was set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TodoDue {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub time: Option<DueTime>,
}

/// A due date's time of day, local.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DueTime {
    pub hour: u32,
    pub minute: u32,
}

/// The old app stored a day with no time as 23:59 local.
const OLD_DAY_ONLY: (i8, i8) = (23, 59);

impl TodoDue {
    /// The due date `text` names, in this Mac's time zone; None when it names none.
    pub fn read(text: &str) -> Option<Self> {
        Self::read_in(text, &TimeZone::system())
    }

    /// `read` in time zone `zone`: a stored value, or an instant (`…Z`, `…+05:30`) seen in `zone`.
    pub fn read_in(text: &str, zone: &TimeZone) -> Option<Self> {
        let text = text.trim();
        if let Ok(day) = Date::strptime("%Y-%m-%d", text) {
            return Some(Self::from_civil(day, None));
        }
        if let Ok(at) = DateTime::strptime("%Y-%m-%dT%H:%M", text) {
            return Some(Self::from_civil(at.date(), Some(at)));
        }
        let at = zone.to_datetime(text.parse::<jiff::Timestamp>().ok()?);
        let time = ((at.hour(), at.minute()) != OLD_DAY_ONLY).then_some(at);
        Some(Self::from_civil(at.date(), time))
    }

    fn from_civil(day: Date, time: Option<DateTime>) -> Self {
        Self {
            year: i32::from(day.year()),
            month: u32::from(day.month().unsigned_abs()),
            day: u32::from(day.day().unsigned_abs()),
            time: time.map(|at| DueTime {
                hour: u32::from(at.hour().unsigned_abs()),
                minute: u32::from(at.minute().unsigned_abs()),
            }),
        }
    }

    /// Its day as (year, month, day), which orders days.
    pub fn day(&self) -> (i32, u32, u32) {
        (self.year, self.month, self.day)
    }

    /// Its order within a day: a set time first, by time; a day with no time last.
    fn time_key(&self) -> (u32, u32) {
        self.time.map_or((24, 0), |time| (time.hour, time.minute))
    }

    /// Orders due dates: soonest day first, then by time.
    pub fn sort_key(&self) -> ((i32, u32, u32), (u32, u32)) {
        (self.day(), self.time_key())
    }

    /// The stored form of a due date.
    pub fn format(&self) -> String {
        let day = format!("{:04}-{:02}-{:02}", self.year, self.month, self.day);
        match self.time {
            Some(time) => format!("{day}T{:02}:{:02}", time.hour, time.minute),
            None => day,
        }
    }
}

/// Today on this Mac, as (year, month, day).
pub fn local_today() -> (i32, u32, u32) {
    let today = jiff::ZonedDateTime::now().date();
    let due = TodoDue::from_civil(today, None);
    due.day()
}

/// `text` in the stored form; text that names no date is kept as it is (never lost), blank is none.
pub fn normalize_due(text: Option<&str>) -> Option<String> {
    let text = text.map(str::trim).filter(|text| !text.is_empty())?;
    Some(TodoDue::read(text).map_or_else(|| text.to_string(), |due| due.format()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<String> {
        TodoDue::read_in(text, &TimeZone::get("Asia/Kolkata").unwrap()).map(|due| due.format())
    }

    // T1: stored forms stay; old instants turn local (23:59 → a day); other text names no date but is kept.
    #[test]
    fn due_dates_read_into_the_one_stored_form() {
        assert_eq!(read("2026-12-24").as_deref(), Some("2026-12-24"));
        assert_eq!(read("2026-12-24T09:30").as_deref(), Some("2026-12-24T09:30"));
        assert_eq!(read("2026-12-24T04:00:00.000Z").as_deref(), Some("2026-12-24T09:30"));
        assert_eq!(read("2026-12-24T18:29:00Z").as_deref(), Some("2026-12-24"));
        assert_eq!(read("next Friday"), None);
        assert_eq!(read(""), None);
        assert_eq!(normalize_due(Some("next Friday")).as_deref(), Some("next Friday"));
        assert_eq!(normalize_due(Some(" ")), None);
    }
}
