import Client
import Foundation
import UI

/// Every word the Upcoming screen shows; Record and Join & Record are the menu bar's too.
public enum CalendarCopy {
    static let title = String(localized: "Upcoming")
    static let today = String(localized: "Today")
    static let previous = String(localized: "Previous")
    static let next = String(localized: "Next")
    static let goToDate = String(localized: "Go to Date")
    static let calendars = String(localized: "Calendars")

    static let offTitle = String(localized: "Calendar integration is off")
    static let offMessage = String(localized: "Turn it on to see your week and record meetings from it.")
    static let openSettings = String(localized: "Open Settings")
    static let needsAccessTitle = String(localized: "Allow calendar access")
    static let needsAccessMessage = String(localized: "Upcoming shows your meetings with a reminder and Record.")
    static let allow = String(localized: "Allow Access")
    static let deniedTitle = String(localized: "Calendar access is off")
    static let deniedMessage = String(localized: "Allow access to your calendars in System Settings.")
    static let openSystemSettings = String(localized: "Open System Settings")
    static let failedTitle = String(localized: "Couldn’t read your calendar")

    static let join = String(localized: "Join")
    static let noCallLink = String(localized: "No call link")
    public static let record = String(localized: "Record")
    public static let joinAndRecord = String(localized: "Join & Record")
    static let openMeeting = String(localized: "Open Meeting")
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

    /// When an event is: "All day", "11:00 – 12:00", or across days "Mon 7 Dec, 22:00 – Tue 8 Dec, 01:00".
    static func when(_ event: CalendarEvent, calendar: Calendar) -> String {
        let start = Date(timeIntervalSince1970: event.startMs / 1000)
        let end = Date(timeIntervalSince1970: event.endMs / 1000)
        if event.isAllDay { return allDay }
        if calendar.isDate(start, inSameDayAs: end) {
            return start.formatted(.dateTime.weekday(.abbreviated).day().month()) + " · "
                + (start..<end).formatted(.interval.hour().minute())
        }
        return (start..<end).formatted(.interval.weekday(.abbreviated).day().month().hour().minute())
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
