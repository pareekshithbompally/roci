import Foundation

/// A speaker's words a streaming model is still revising: who (You or Others) and the words, still settling.
public struct SidePartial: Sendable, Hashable {
    public var speaker: String
    public var text: String

    public init(speaker: String, text: String) {
        self.speaker = speaker
        self.text = text
    }
}
