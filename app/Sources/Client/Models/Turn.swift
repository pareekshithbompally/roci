import Foundation

/// One speaker's stretch of talk, as Rust joins it: from `startMs`, with the quiet before it when that was a pause.
public struct Turn: Sendable, Hashable {
    public var speaker: String?
    public var startMs: Int
    public var text: String
    public var pauseBeforeMs: Int?
    /// The summary's chapter it falls in, by its place; nil before the first or without chapters.
    public var chapter: Int?
    /// Each line it joins, in order; none without timings (an import).
    public var lines: [TurnLine]

    public init(
        speaker: String?, startMs: Int, text: String, pauseBeforeMs: Int? = nil, chapter: Int? = nil,
        lines: [TurnLine] = []
    ) {
        self.speaker = speaker
        self.startMs = startMs
        self.text = text
        self.pauseBeforeMs = pauseBeforeMs
        self.chapter = chapter
        self.lines = lines
    }
}

/// One line of a turn: its words' place in the turn's text, said from `startMs`.
public struct TurnLine: Sendable, Hashable {
    public var startMs: Int
    public var range: TextRange

    public init(startMs: Int, range: TextRange) {
        self.startMs = startMs
        self.range = range
    }
}
