import Foundation

/// A calendar event to add or change, whole: what it will be.
public struct EventDraft: Sendable, Hashable {
    /// One occurrence of a saved event, when it is now.
    public struct Occurrence: Sendable, Hashable {
        public var eventId: String
        public var start: Date
        public var end: Date

        public init(eventId: String, start: Date, end: Date) {
            self.eventId = eventId
            self.start = start
            self.end = end
        }
    }

    /// The occurrence it changes; nil for a new event.
    public var original: Occurrence?
    public var title: String
    /// An all-day event's are its first and last days' starts.
    public var start: Date
    public var end: Date
    public var isAllDay: Bool
    public var location: String?
    public var notes: String?
    /// The calendar a new event goes to (nil: the default one), or the one it is in.
    public var calendarName: String?

    public init(
        original: Occurrence? = nil, title: String, start: Date, end: Date, isAllDay: Bool = false,
        location: String? = nil, notes: String? = nil, calendarName: String? = nil
    ) {
        self.original = original
        self.title = title
        self.start = start
        self.end = end
        self.isAllDay = isAllDay
        self.location = location
        self.notes = notes
        self.calendarName = calendarName
    }
}
