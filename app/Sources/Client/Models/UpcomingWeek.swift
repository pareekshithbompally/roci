import Foundation

/// What an occurrence offers now.
public enum RecordAction: Sendable, Hashable {
    case record, joinAndRecord
}

/// One occurrence as Upcoming shows it: Rust decided its meeting, invitees, notes and action.
public struct UpcomingEvent: Sendable, Hashable, Identifiable {
    public var event: CalendarEvent
    /// `id@start`: one occurrence of a recurring event.
    public var occurrenceKey: String
    /// The meeting recorded from this occurrence.
    public var meetingId: String?
    /// Who's invited and hasn't declined: the first few, and how many more.
    public var invitees: [String]
    public var moreInvitees: Int
    /// The notes as a person reads them.
    public var notes: String?
    public var action: RecordAction?

    public var id: String { occurrenceKey }

    public init(
        event: CalendarEvent, occurrenceKey: String, meetingId: String? = nil, invitees: [String] = [],
        moreInvitees: Int = 0, notes: String? = nil, action: RecordAction? = nil
    ) {
        self.event = event
        self.occurrenceKey = occurrenceKey
        self.meetingId = meetingId
        self.invitees = invitees
        self.moreInvitees = moreInvitees
        self.notes = notes
        self.action = action
    }
}

/// A span of the calendar as Upcoming shows it.
public struct UpcomingWeek: Sendable, Hashable {
    /// The Calendar integration is on.
    public var enabled: Bool
    public var events: [UpcomingEvent]
    /// When an offer next opens or closes: read the week again then.
    public var nextChangeAt: Date?

    public init(enabled: Bool, events: [UpcomingEvent] = [], nextChangeAt: Date? = nil) {
        self.enabled = enabled
        self.events = events
        self.nextChangeAt = nextChangeAt
    }
}
