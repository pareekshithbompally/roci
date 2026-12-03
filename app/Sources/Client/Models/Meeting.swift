import Foundation

public struct Meeting: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var inputSource: String?
    public var status: MeetingStatus
    public var calendarEventId: String?
    public var calendarMeta: String?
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
        calendarMeta: String? = nil,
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
        self.calendarMeta = calendarMeta
        self.createdAt = createdAt
        self.updatedAt = updatedAt
        self.categories = categories
        self.recordingFilename = recordingFilename
        self.audioRemovedAt = audioRemovedAt
    }
}
