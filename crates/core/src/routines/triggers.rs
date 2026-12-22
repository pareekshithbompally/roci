//! What starts a routine, and when a schedule is next due.

use jiff::civil::Weekday;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// How long before a meeting a routine can start, in minutes.
pub const LEAD_MINUTES: std::ops::RangeInclusive<u32> = 5..=120;
/// The lead times the form offers, in minutes.
pub const LEAD_MINUTE_OPTIONS: [u32; 6] = [5, 10, 15, 30, 60, 120];
const MINUTE_MS: i64 = 60_000;
/// Days looked through for a schedule's times: every weekday, and one more for a time already past today.
const DAYS_SEARCHED: i64 = 8;

/// What starts a routine: the one list of what the app can run on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Trigger {
    /// On these weekdays (Monday is 1, Sunday 7) at this time on the device's clock.
    Schedule { days: Vec<u8>, hour: u8, minute: u8 },
    /// This many minutes before each calendar meeting.
    BeforeMeeting { minutes: u32 },
    /// The first time a meeting's summary is saved.
    SummaryReady,
    /// Only by Run Now.
    ByHand,
}

impl Trigger {
    /// The trigger as it is kept: its days in order, each once; `InvalidInput` for one that could never fire.
    pub fn check(self) -> Result<Self> {
        match self {
            Self::Schedule { mut days, hour, minute } => {
                days.sort_unstable();
                days.dedup();
                if days.is_empty() || days.iter().any(|day| !(1..=7).contains(day)) {
                    return Err(Error::InvalidInput("a schedule needs days from 1 (Monday) to 7".into()));
                }
                if hour > 23 || minute > 59 {
                    return Err(Error::InvalidInput(
                        "a schedule needs a time from 00:00 to 23:59".into(),
                    ));
                }
                Ok(Self::Schedule { days, hour, minute })
            }
            Self::BeforeMeeting { minutes } if !LEAD_MINUTES.contains(&minutes) => Err(Error::InvalidInput(format!(
                "a routine starts {} to {} minutes before a meeting",
                LEAD_MINUTES.start(),
                LEAD_MINUTES.end()
            ))),
            other => Ok(other),
        }
    }

    /// The first time after `after` (Unix ms) a schedule is due; None for every other trigger.
    pub fn find_next(&self, after: i64, zone: &TimeZone) -> Option<i64> {
        (0..=DAYS_SEARCHED)
            .filter_map(|days| self.find_time_on(after, days, zone))
            .find(|at| *at > after)
    }

    /// The latest time up to `now` a schedule was due.
    fn find_latest(&self, now: i64, zone: &TimeZone) -> Option<i64> {
        (0..=DAYS_SEARCHED)
            .filter_map(|days| self.find_time_on(now, -days, zone))
            .find(|at| *at <= now)
    }

    /// The missed time a schedule still runs for: the latest since `due`, in the first half of the gap to the next one.
    pub fn find_owed(&self, due: i64, now: i64, zone: &TimeZone) -> Option<i64> {
        let latest = self.find_latest(now, zone).filter(|at| *at >= due)?;
        let next = self.find_next(now, zone)?;
        (now - latest < (next - latest) / 2).then_some(latest)
    }

    /// The schedule's time on the day `days` from `from`'s; None when that weekday isn't one of its own.
    fn find_time_on(&self, from: i64, days: i64, zone: &TimeZone) -> Option<i64> {
        let Self::Schedule {
            days: weekdays,
            hour,
            minute,
        } = self
        else {
            return None;
        };
        let start = Timestamp::from_millisecond(from).ok()?.to_zoned_datetime(zone.clone());
        let date = start.date().checked_add(days.days()).ok()?;
        if !weekdays.contains(&number_of(date.weekday())) {
            return None;
        }
        let at = date.at(i8::try_from(*hour).ok()?, i8::try_from(*minute).ok()?, 0, 0);
        Some(at.to_zoned_datetime(zone.clone()).ok()?.timestamp().as_millisecond())
    }

    /// When a routine that starts before a meeting is due for one starting at `start_at`.
    pub fn find_lead(&self, start_at: i64) -> Option<i64> {
        match self {
            Self::BeforeMeeting { minutes } => Some(start_at - i64::from(*minutes) * MINUTE_MS),
            _ => None,
        }
    }
}

/// Monday is 1, Sunday 7.
fn number_of(day: Weekday) -> u8 {
    day.to_monday_one_offset().unsigned_abs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::ZonedDateTime;

    fn at(text: &str) -> i64 {
        let zoned: ZonedDateTime = format!("{text}[Europe/London]").parse().unwrap();
        zoned.timestamp().as_millisecond()
    }

    fn weekly(days: &[u8], hour: u8) -> Trigger {
        Trigger::Schedule {
            days: days.to_vec(),
            hour,
            minute: 0,
        }
    }

    // T1: a schedule fires on the wrong day or hour, or drifts when the clocks change (29 March 2026).
    #[test]
    fn a_schedule_keeps_its_local_time() {
        let zone = TimeZone::get("Europe/London").unwrap();
        let friday = weekly(&[5], 16);
        assert_eq!(
            friday.find_next(at("2026-03-27T15:59"), &zone),
            Some(at("2026-03-27T16:00"))
        );
        assert_eq!(
            friday.find_next(at("2026-03-27T16:00"), &zone),
            Some(at("2026-04-03T16:00"))
        );
        assert_eq!(Trigger::SummaryReady.find_next(0, &zone), None);
    }

    // T2: a missed time runs far too late, twice over, or not at all.
    #[test]
    fn a_missed_time_is_owed_once_and_only_while_it_matters() {
        let zone = TimeZone::get("Europe/London").unwrap();
        let daily = weekly(&[1, 2, 3, 4, 5, 6, 7], 8);
        let due = at("2026-06-01T08:00");
        // Asleep for three days: only the last morning, and only until the evening.
        assert_eq!(
            daily.find_owed(due, at("2026-06-04T14:00"), &zone),
            Some(at("2026-06-04T08:00"))
        );
        assert_eq!(daily.find_owed(due, at("2026-06-04T22:00"), &zone), None);
        let friday = weekly(&[5], 16);
        let due = at("2026-06-05T16:00");
        assert_eq!(friday.find_owed(due, at("2026-06-08T09:00"), &zone), Some(due));
        assert_eq!(
            friday.find_owed(at("2026-06-12T16:00"), at("2026-06-08T09:00"), &zone),
            None
        );
    }

    #[test]
    fn a_trigger_that_could_never_fire_is_refused() {
        assert!(weekly(&[], 8).check().is_err());
        assert!(weekly(&[8], 8).check().is_err());
        assert!(weekly(&[1], 24).check().is_err());
        assert!(Trigger::BeforeMeeting { minutes: 0 }.check().is_err());
        assert_eq!(weekly(&[5, 1, 5], 8).check().unwrap(), weekly(&[1, 5], 8));
    }
}
