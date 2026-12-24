import Client
import Foundation
import UI

/// Every word the Calendar shows; Record and Join & Record are the menu bar's too.
public enum CalendarCopy {
    static let title = String(localized: "Calendar")
    static let today = String(localized: "Today")
    static let previous = String(localized: "Previous")
    static let next = String(localized: "Next")
    static let goToDate = String(localized: "Go to Date")
    static let calendars = String(localized: "Calendars")

    static let offTitle = String(localized: "Calendar integration is off")
    static let offMessage = String(localized: "Turn it on to see your week and record meetings from it.")
    static let openSettings = String(localized: "Open Settings")
    static let needsAccessTitle = String(localized: "Allow calendar access")
    static let needsAccessMessage = String(localized: "Calendar shows your meetings with a reminder and Record.")
    static let allow = String(localized: "Allow Access")
    static let deniedTitle = String(localized: "Calendar access is off")
    static let deniedMessage = String(localized: "Allow access to your calendars in System Settings.")
    static let openSystemSettings = String(localized: "Open System Settings")
    static let failedTitle = String(localized: "Couldn’t read your calendar")

    static let join = String(localized: "Join")
    static let noCallLink = String(localized: "No call link")
    public static let record = String(localized: "Record")
    public static let joinAndRecord = String(localized: "Join & Record")
    static let invitees = String(localized: "Invitees")
    static let calendar = String(localized: "Calendar")
    static let allDay = String(localized: "All day")
    static let when = String(localized: "When")
    static let location = String(localized: "Location")

    /// The span shown, as the toolbar's subtitle: "7 – 13 Dec 2026", or one day ("Wed 9 Dec 2026").
    static func span(_ days: [Date]) -> String {
        guard let first = days.first, let last = days.last else { return "" }
        if days.count == 1 { return first.formatted(.dateTime.weekday(.abbreviated).day().month().year()) }
        return (first..<last).formatted(.interval.day().month(.abbreviated).year())
    }

    /// When an event is: "All day", "Mon 7 Dec · 11:00 – 12:00", or across days "Mon 7 Dec, 22:00 – Tue 8 Dec, 01:00".
    static func when(_ event: CalendarEvent, calendar: Calendar) -> String {
        event.isAllDay ? allDay : when(from: event.start, to: event.end, calendar: calendar)
    }

    static func when(from start: Date, to end: Date, calendar: Calendar) -> String {
        if calendar.isDate(start, inSameDayAs: end) { return day(start) + " · " + time(from: start, to: end) }
        return (start..<end).formatted(.interval.weekday(.abbreviated).day().month().hour().minute())
    }

    /// When a suggested event is, its day named even when it lasts all day.
    static func when(_ draft: EventDraft, calendar: Calendar) -> String {
        guard draft.isAllDay else { return when(from: draft.start, to: draft.end, calendar: calendar) }
        let days =
            calendar.isDate(draft.start, inSameDayAs: draft.end)
            ? day(draft.start) : (draft.start..<draft.end).formatted(.interval.day().month(.abbreviated))
        return days + " · " + allDay
    }

    /// An event's hours, on a list that names its day: "11:00 – 12:00".
    static func time(_ event: CalendarEvent, calendar: Calendar) -> String {
        guard !event.isAllDay, calendar.isDate(event.start, inSameDayAs: event.end) else {
            return when(event, calendar: calendar)
        }
        return time(from: event.start, to: event.end)
    }

    /// "Mon 7 Dec".
    static func day(_ date: Date) -> String {
        date.formatted(.dateTime.weekday(.abbreviated).day().month())
    }

    private static func time(from start: Date, to end: Date) -> String {
        (start..<end).formatted(.interval.hour().minute())
    }

    /// The days from `start` up to `end`, named as the toolbar names them.
    static func span(from start: Date, to end: Date, calendar: Calendar) -> String {
        let last = calendar.startOfDay(for: end.addingTimeInterval(-1))
        return span(calendar.isDate(start, inSameDayAs: last) ? [start] : [start, last])
    }

    static func count(_ events: Int) -> String {
        switch events {
        case 0: String(localized: "No events")
        case 1: String(localized: "1 event")
        default: String(localized: "\(events) events")
        }
    }

    /// An occurrence's details: when, where, who's invited, and its calendar.
    static func facts(_ upcoming: UpcomingEvent, calendar: Calendar) -> [Fact] {
        let event = upcoming.event
        let entries: [(String, String?)] = [
            (when, self.when(event, calendar: calendar)), (location, event.location),
            (self.invitees, upcoming.invitees.isEmpty ? nil : invitees(upcoming)), (self.calendar, event.calendarName),
        ]
        return entries.compactMap { label, value in value.map { Fact(label, $0) } }
    }

    /// "Asha Rao, Ben Ortiz +2".
    static func invitees(_ upcoming: UpcomingEvent) -> String {
        let names = upcoming.invitees.formatted(.list(type: .and, width: .narrow))
        return upcoming.moreInvitees > 0 ? "\(names) +\(upcoming.moreInvitees)" : names
    }
}

extension CalendarEvent {
    var start: Date { Date(timeIntervalSince1970: startMs / 1000) }
    var end: Date { Date(timeIntervalSince1970: endMs / 1000) }
}
