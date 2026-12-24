import Foundation

public struct EntityRelation: Sendable, Hashable {
    public var relation: String
    public var otherId: String
    public var other: String
    public var otherType: String
    public var outgoing: Bool
    /// The newest meeting that stated it; nil when the user did.
    public var meeting: MeetingRef?

    public init(
        relation: String,
        otherId: String,
        other: String,
        otherType: String,
        outgoing: Bool,
        meeting: MeetingRef?
    ) {
        self.relation = relation
        self.otherId = otherId
        self.other = other
        self.otherType = otherType
        self.outgoing = outgoing
        self.meeting = meeting
    }
}
