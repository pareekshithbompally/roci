import Foundation

/// A meeting's notes: one document, its plain text (what Rust reads) and its rich-text formatting (what the app reads).
public struct MeetingNotes: Sendable, Hashable {
    public var text: String
    public var formatting: Data?
    public var updatedAt: Date?

    public init(text: String = "", formatting: Data? = nil, updatedAt: Date? = nil) {
        self.text = text
        self.formatting = formatting
        self.updatedAt = updatedAt
    }
}
