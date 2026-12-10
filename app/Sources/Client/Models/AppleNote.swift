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

/// A meeting's section headings, in the user's language (Rust renders Apple Notes notes and exports with them).
public struct NoteHeadings: Sendable, Hashable {
    /// The app's own wording.
    public static let standard = NoteHeadings(
        summary: String(localized: "Summary"), keyPoints: String(localized: "Key points"),
        decisions: String(localized: "Decisions"), actionItems: String(localized: "Action items"),
        nextSteps: String(localized: "Next steps"), chapters: String(localized: "Chapters"),
        transcript: String(localized: "Transcript"))

    public var summary: String
    public var keyPoints: String
    public var decisions: String
    public var actionItems: String
    public var nextSteps: String
    public var chapters: String
    public var transcript: String

    public init(
        summary: String, keyPoints: String, decisions: String, actionItems: String, nextSteps: String,
        chapters: String, transcript: String
    ) {
        self.summary = summary
        self.keyPoints = keyPoints
        self.decisions = decisions
        self.actionItems = actionItems
        self.nextSteps = nextSteps
        self.chapters = chapters
        self.transcript = transcript
    }
}
