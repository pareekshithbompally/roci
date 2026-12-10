import Foundation

/// A meeting's summary in its sections, typed by Rust; its action items are the meeting's to-dos.
public struct MeetingSummary: Sendable, Hashable {
    public var overview: String
    public var keyPoints: [String]
    public var decisions: [String]
    public var nextSteps: [String]
    public var filledNotes: [FilledNote]
    public var chapters: [Chapter]
    public var updatedAt: Date

    public init(
        overview: String, keyPoints: [String] = [], decisions: [String] = [], nextSteps: [String] = [],
        filledNotes: [FilledNote] = [], chapters: [Chapter] = [], updatedAt: Date
    ) {
        self.overview = overview
        self.keyPoints = keyPoints
        self.decisions = decisions
        self.nextSteps = nextSteps
        self.filledNotes = filledNotes
        self.chapters = chapters
        self.updatedAt = updatedAt
    }
}
