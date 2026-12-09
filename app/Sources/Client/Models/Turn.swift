import Foundation

/// One speaker's stretch of talk, as Rust joins it: from `startMs`, with the quiet before it when that was a pause.
public struct Turn: Sendable, Hashable {
    public var speaker: String?
    public var startMs: Int
    public var text: String
    public var pauseBeforeMs: Int?

    public init(speaker: String?, startMs: Int, text: String, pauseBeforeMs: Int? = nil) {
        self.speaker = speaker
        self.startMs = startMs
        self.text = text
        self.pauseBeforeMs = pauseBeforeMs
    }
}
