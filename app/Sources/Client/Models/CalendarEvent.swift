import Foundation

public struct CalendarEvent: Sendable, Hashable {
    public var eventId: String
    public var title: String
    public var startDate: String
    public var endDate: String
    public var startMs: Double
    public var endMs: Double
    public var organizerName: String?
    public var organizerEmail: String?
    public var attendees: [Attendee]
    public var location: String?
    public var notes: String?
    public var url: String?
    public var calendarName: String
    public var calendarColor: String?
    public var isAllDay: Bool
    public var isCancelled: Bool
    public var isFree: Bool
    public var meetingUrl: String?
    public var meetingProvider: String?

    public init(
        eventId: String,
        title: String,
        startDate: String,
        endDate: String,
        startMs: Double,
        endMs: Double,
        organizerName: String? = nil,
        organizerEmail: String? = nil,
        attendees: [Attendee],
        location: String? = nil,
        notes: String? = nil,
        url: String? = nil,
        calendarName: String,
        calendarColor: String? = nil,
        isAllDay: Bool,
        isCancelled: Bool,
        isFree: Bool,
        meetingUrl: String? = nil,
        meetingProvider: String? = nil
    ) {
        self.eventId = eventId
        self.title = title
        self.startDate = startDate
        self.endDate = endDate
        self.startMs = startMs
        self.endMs = endMs
        self.organizerName = organizerName
        self.organizerEmail = organizerEmail
        self.attendees = attendees
        self.location = location
        self.notes = notes
        self.url = url
        self.calendarName = calendarName
        self.calendarColor = calendarColor
        self.isAllDay = isAllDay
        self.isCancelled = isCancelled
        self.isFree = isFree
        self.meetingUrl = meetingUrl
        self.meetingProvider = meetingProvider
    }
}
