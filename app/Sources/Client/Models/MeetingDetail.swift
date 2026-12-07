import Foundation

public struct MeetingDetail: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var inputSource: String?
    public var status: MeetingStatus
    public var calendarEventId: String?
    /// The calendar event's participants by name or address, when it was recorded from one.
    public var participants: [String]
    public var createdAt: Date
    public var updatedAt: Date
    public var categories: [String]
    public var audioRemovedAt: Date?
    public var transcript: Transcript?
    public var summary: MeetingSummary?
    public var recordings: [Recording]
    public var notes: [Note]
    public var todos: [Todo]

    public init(
        id: String,
        title: String,
        inputSource: String? = nil,
        status: MeetingStatus,
        calendarEventId: String? = nil,
        participants: [String] = [],
        createdAt: Date,
        updatedAt: Date,
        categories: [String],
        audioRemovedAt: Date? = nil,
        transcript: Transcript? = nil,
        summary: MeetingSummary? = nil,
        recordings: [Recording],
        notes: [Note],
        todos: [Todo]
    ) {
        self.id = id
        self.title = title
        self.inputSource = inputSource
        self.status = status
        self.calendarEventId = calendarEventId
        self.participants = participants
        self.createdAt = createdAt
        self.updatedAt = updatedAt
        self.categories = categories
        self.audioRemovedAt = audioRemovedAt
        self.transcript = transcript
        self.summary = summary
        self.recordings = recordings
        self.notes = notes
        self.todos = todos
    }
}
