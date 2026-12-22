//! Dates, times and the time zone, all local, formatted for prompts.

use jiff::ZonedDateTime as Zoned;
use jiff::civil::Weekday;
use jiff::tz::TimeZone;

/// The weekday's English name, as `toLocaleDateString('en-US', { weekday: 'long' })` wrote it.
fn read_weekday(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Monday => "Monday",
        Weekday::Tuesday => "Tuesday",
        Weekday::Wednesday => "Wednesday",
        Weekday::Thursday => "Thursday",
        Weekday::Friday => "Friday",
        Weekday::Saturday => "Saturday",
        Weekday::Sunday => "Sunday",
    }
}

fn format_date(at: &Zoned) -> String {
    format!("{:04}-{:02}-{:02}", at.year(), at.month(), at.day())
}

fn format_time(at: &Zoned) -> String {
    format!("{:02}:{:02}", at.hour(), at.minute())
}

/// The time zone's IANA name (`Europe/Berlin`); `UTC` when the system names none.
fn read_zone_name(tz: &TimeZone) -> &str {
    tz.iana_name().unwrap_or("UTC")
}

/// Call once per request and thread it through, so one request never sees two different times.
pub fn format_temporal_context(now: &Zoned) -> String {
    format!(
        "Current date: {} ({}). Time: {} local. Timezone: {}.",
        format_date(now),
        read_weekday(now.weekday()),
        format_time(now),
        read_zone_name(now.time_zone())
    )
}

/// The chat system prompt's time line: only what stays the same between turns, so the prompt's start can be cached.
pub fn format_chat_time_context(tz: &TimeZone) -> String {
    format!(
        "Timezone: {}. Each user message starts with when it was sent, in local time; the latest one is the current time.",
        read_zone_name(tz)
    )
}

/// When a chat message was sent, as it leads that message for the model; fixed once sent.
pub fn format_sent_at(timestamp_ms: i64, tz: &TimeZone) -> String {
    format!("[Sent {}]", format_moment(timestamp_ms, tz))
}

/// A moment as the model reads one: its weekday, date and local time.
pub fn format_moment(timestamp_ms: i64, tz: &TimeZone) -> String {
    let at = jiff::Timestamp::from_millisecond(timestamp_ms)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(tz.clone());
    format!(
        "{} {} {}",
        read_weekday(at.weekday()),
        format_date(&at),
        format_time(&at)
    )
}

/// Now, in this device's time zone.
pub fn read_now() -> Zoned {
    Zoned::now()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn berlin() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap_or(TimeZone::UTC)
    }

    #[test]
    fn uses_the_local_date_not_utc() {
        // Just after midnight in Berlin is still the 20th there (the 19th in UTC).
        let now = jiff::civil::date(2026, 11, 20)
            .at(0, 21, 0, 0)
            .to_zoned_datetime(berlin())
            .unwrap_or_default();
        assert_eq!(
            format_temporal_context(&now),
            "Current date: 2026-11-20 (Friday). Time: 00:21 local. Timezone: Europe/Berlin."
        );
    }

    #[test]
    fn keeps_the_clock_out_of_the_system_prompt() {
        assert_eq!(
            format_chat_time_context(&berlin()),
            "Timezone: Europe/Berlin. Each user message starts with when it was sent, in local time; the latest one is the current time."
        );
    }

    #[test]
    fn stamps_each_message_with_its_own_local_send_time() {
        let at = jiff::civil::date(2026, 11, 20)
            .at(22, 40, 0, 0)
            .to_zoned_datetime(berlin())
            .unwrap_or_default();
        assert_eq!(
            format_sent_at(at.timestamp().as_millisecond(), &berlin()),
            "[Sent Friday 2026-11-20 22:40]"
        );
    }
}
