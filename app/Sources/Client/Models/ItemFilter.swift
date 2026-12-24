import Foundation

public struct ItemFilter: Sendable, Hashable {
    public var kind: ItemKind?
    public var since: Date?
    public var until: Date?
    public var statuses: [String]?
    public var calendarEvent: String?

    public init(
        kind: ItemKind? = nil,
        since: Date? = nil,
        until: Date? = nil,
        statuses: [String]? = nil,
        calendarEvent: String? = nil
    ) {
        self.kind = kind
        self.since = since
        self.until = until
        self.statuses = statuses
        self.calendarEvent = calendarEvent
    }
}
