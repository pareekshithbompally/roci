import Foundation

public struct MeetingInput: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String?
    public var inputSource: String?
    public var calendarEventId: String?
    public var calendarMeta: String?
    public var categories: [String]?
    public var createdAt: Date?

    public init(
        id: String,
        title: String? = nil,
        inputSource: String? = nil,
        calendarEventId: String? = nil,
        calendarMeta: String? = nil,
        categories: [String]? = nil,
        createdAt: Date? = nil
    ) {
        self.id = id
        self.title = title
        self.inputSource = inputSource
        self.calendarEventId = calendarEventId
        self.calendarMeta = calendarMeta
        self.categories = categories
        self.createdAt = createdAt
    }
}
