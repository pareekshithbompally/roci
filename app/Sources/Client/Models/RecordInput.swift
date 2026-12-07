import Foundation

public struct RecordInput: Sendable, Hashable {
    /// nil: Settings › General's capture source.
    public var source: CaptureSource?
    public var title: String
    /// The calendar event it records, when there is one (Rust keeps its id and details with the meeting).
    public var calendarEvent: CalendarEvent?

    public init(source: CaptureSource? = nil, title: String, calendarEvent: CalendarEvent? = nil) {
        self.source = source
        self.title = title
        self.calendarEvent = calendarEvent
    }
}
