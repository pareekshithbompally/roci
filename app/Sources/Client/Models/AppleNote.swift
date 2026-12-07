import Foundation

/// A meeting as an Apple Notes note (Rust decides and renders it): the app puts the meeting's date, in the user's
/// locale, between `headHtml` and `bodyHtml`, and writes it to `folder`, updating the note that has `tag`.
public struct AppleNote: Sendable, Hashable {
    public var folder: String
    public var tag: String
    public var title: String
    public var createdAt: Date
    public var headHtml: String
    public var bodyHtml: String

    public init(folder: String, tag: String, title: String, createdAt: Date, headHtml: String, bodyHtml: String) {
        self.folder = folder
        self.tag = tag
        self.title = title
        self.createdAt = createdAt
        self.headHtml = headHtml
        self.bodyHtml = bodyHtml
    }
}

/// An Apple Notes note's headings, in the user's language (Rust renders the note with them).
public struct NoteHeadings: Sendable, Hashable {
    public var summary: String
    public var keyPoints: String
    public var decisions: String
    public var actionItems: String
    public var nextSteps: String
    public var transcript: String

    public init(
        summary: String, keyPoints: String, decisions: String, actionItems: String, nextSteps: String,
        transcript: String
    ) {
        self.summary = summary
        self.keyPoints = keyPoints
        self.decisions = decisions
        self.actionItems = actionItems
        self.nextSteps = nextSteps
        self.transcript = transcript
    }
}
