import Foundation

/// A chat's header: its row and the model it keeps; its messages come a page at a time.
public struct Chat: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var meetingId: String?
    public var lastMessageAt: Date
    /// The model the chat keeps, as Rust decides it; nil until a reply has gone through.
    public var model: ModelRef?

    public init(
        id: String,
        title: String,
        meetingId: String? = nil,
        lastMessageAt: Date,
        model: ModelRef? = nil
    ) {
        self.id = id
        self.title = title
        self.meetingId = meetingId
        self.lastMessageAt = lastMessageAt
        self.model = model
    }
}
