import Foundation

/// A meeting's notes: one Markdown document.
public struct MeetingNotes: Sendable, Hashable {
    public var text: String
    public var updatedAt: Date?

    public init(text: String = "", updatedAt: Date? = nil) {
        self.text = text
        self.updatedAt = updatedAt
    }
}
