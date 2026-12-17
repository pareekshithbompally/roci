import Foundation

/// A note as Apple Notes has it.
public struct AppleNote: Sendable, Hashable {
    public var id: String
    public var title: String
    /// Its words, without formatting.
    public var text: String

    public init(id: String, title: String, text: String) {
        self.id = id
        self.title = title
        self.text = text
    }
}

/// How a meeting's note is worded, in the user's language and locale (Rust renders it).
public struct NoteWording: Sendable, Hashable {
    public var headings: NoteHeadings
    /// The meeting's date and time.
    public var date: String
    /// The link back to the meeting, as Markdown.
    public var openLink: String

    public init(headings: NoteHeadings = .standard, date: String, openLink: String) {
        self.headings = headings
        self.date = date
        self.openLink = openLink
    }
}

/// A meeting's section headings, in the user's language (Rust writes Apple Notes notes and exports with them).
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
