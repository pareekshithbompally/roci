import Foundation

/// The in-call transcript as Rust gives it: turns heard so far, words still being revised, and why it stopped if it did.
public struct LiveDraft: Sendable, Hashable {
    public var meetingId: String?
    public var turns: [Turn]
    public var live: Bool
    public var reason: String
    public var partial: [SidePartial]

    public init(
        meetingId: String? = nil, turns: [Turn] = [], live: Bool = false, reason: String = "",
        partial: [SidePartial] = []
    ) {
        self.meetingId = meetingId
        self.turns = turns
        self.live = live
        self.reason = reason
        self.partial = partial
    }
}
