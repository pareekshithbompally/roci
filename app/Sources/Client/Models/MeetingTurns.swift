import Foundation

/// A stretch of a meeting's transcript turns and how many it has in all (`getMeetingTurns`).
public struct MeetingTurns: Sendable, Hashable {
    public var turns: [Turn]
    public var total: Int

    public init(turns: [Turn], total: Int) {
        self.turns = turns
        self.total = total
    }
}
