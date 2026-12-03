import Foundation

public struct EntityRelation: Sendable, Hashable {
    public var relation: String
    public var other: String
    public var otherType: String
    public var outgoing: Bool
    public var meetingId: String

    public init(
        relation: String,
        other: String,
        otherType: String,
        outgoing: Bool,
        meetingId: String
    ) {
        self.relation = relation
        self.other = other
        self.otherType = otherType
        self.outgoing = outgoing
        self.meetingId = meetingId
    }
}
