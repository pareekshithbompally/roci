import Foundation

public struct Meeting: Sendable, Hashable, Identifiable {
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
    public var recordingFilename: String?
    public var audioRemovedAt: Date?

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
        recordingFilename: String? = nil,
        audioRemovedAt: Date? = nil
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
        self.recordingFilename = recordingFilename
        self.audioRemovedAt = audioRemovedAt
    }
}
