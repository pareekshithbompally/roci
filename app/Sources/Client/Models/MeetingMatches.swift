import Foundation

/// Where a find (⌘F) matches on a meeting's page, in its order; empty where none (Rust's word rules, as ⌘K's).
public struct MeetingMatches: Sendable, Hashable {
    public var chapters: [ChapterMatch]
    public var turns: [[TextRange]]

    public init(chapters: [ChapterMatch] = [], turns: [[TextRange]] = []) {
        self.chapters = chapters
        self.turns = turns
    }
}

/// A chapter's matches in its title and in its line.
public struct ChapterMatch: Sendable, Hashable {
    public var title: [TextRange]
    public var summary: [TextRange]

    public init(title: [TextRange] = [], summary: [TextRange] = []) {
        self.title = title
        self.summary = summary
    }

    public var isMatch: Bool { !title.isEmpty || !summary.isEmpty }
}
