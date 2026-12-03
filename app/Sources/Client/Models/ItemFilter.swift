import Foundation

public struct ItemFilter: Sendable, Hashable {
    public var kind: ItemKind?
    public var since: Date?
    public var until: Date?
    public var words: [String]?
    public var statuses: [String]?
    public var calendarEvent: String?

    public init(
        kind: ItemKind? = nil,
        since: Date? = nil,
        until: Date? = nil,
        words: [String]? = nil,
        statuses: [String]? = nil,
        calendarEvent: String? = nil
    ) {
        self.kind = kind
        self.since = since
        self.until = until
        self.words = words
        self.statuses = statuses
        self.calendarEvent = calendarEvent
    }
}
