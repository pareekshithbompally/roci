import Foundation

public struct LiveDraft: Sendable, Hashable {
    public var meetingId: String?
    public var entries: [LiveEntry]
    public var live: Bool
    public var reason: String
    public var partial: [SidePartial]

    public init(
        meetingId: String? = nil,
        entries: [LiveEntry],
        live: Bool,
        reason: String,
        partial: [SidePartial]
    ) {
        self.meetingId = meetingId
        self.entries = entries
        self.live = live
        self.reason = reason
        self.partial = partial
    }
}
