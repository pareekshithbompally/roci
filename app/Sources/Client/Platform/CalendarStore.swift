import Foundation

/// The user's calendars (EventKit), for reminders and call detection. Throws `PlatformFailure`. The app calls
/// `BackendClient.reportCalendarChanged()` when the store changes.
public protocol CalendarStore: AnyObject, Sendable {
    func events(start: Date, end: Date) throws -> [CalendarEvent]
}
