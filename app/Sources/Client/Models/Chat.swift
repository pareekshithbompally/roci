import Foundation

/// A chat's header: its row, the model it keeps and its waiting proposals; its messages come a page at a time.
public struct Chat: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var meetingId: String?
    public var lastMessageAt: Date
    /// The model the chat keeps, as Rust decides it; nil until a reply has gone through.
    public var model: ModelRef?
    /// The writes its replies proposed that still wait for an answer.
    public var proposals: [ApprovalRequest]

    public init(
        id: String,
        title: String,
        meetingId: String? = nil,
        lastMessageAt: Date,
        model: ModelRef? = nil,
        proposals: [ApprovalRequest] = []
    ) {
        self.id = id
        self.title = title
        self.meetingId = meetingId
        self.lastMessageAt = lastMessageAt
        self.model = model
        self.proposals = proposals
    }
}
