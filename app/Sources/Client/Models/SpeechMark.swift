import Foundation

/// A stretch of spoken text Read Aloud reached, and when it starts (ms from its chunk's start, or a saved file's).
public struct SpeechMark: Sendable, Hashable {
    /// What a mark covers.
    public enum Unit: Sendable, Hashable {
        case sentence, word
    }

    public var text: String
    /// Where `text` starts in its chunk's text, in characters (a sentence: 0).
    public var offset: Int
    public var atMs: UInt64
    public var unit: Unit
    /// Timed by the voice itself, not measured afterwards.
    public var native: Bool

    public init(text: String, offset: Int = 0, atMs: UInt64, unit: Unit, native: Bool) {
        self.text = text
        self.offset = offset
        self.atMs = atMs
        self.unit = unit
        self.native = native
    }
}
