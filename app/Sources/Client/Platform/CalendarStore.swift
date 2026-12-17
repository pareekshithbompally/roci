import Foundation

/// The user's calendars (EventKit), for reminders, call detection and the chat. Throws `PlatformFailure`. The app calls
/// `BackendClient.reportCalendarChanged()` when the store changes.
public protocol CalendarStore: AnyObject, Sendable {
    /// Whether the calendar may be used, asking the person while undecided.
    func requestAccess() async -> Bool
    func events(start: Date, end: Date) throws -> [CalendarEvent]
    /// Adds an event, or changes the one occurrence `draft.original` names.
    func save(_ draft: EventDraft) throws
}
