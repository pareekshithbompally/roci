import Foundation

public struct Timed: Sendable, Hashable {
    public var segments: [TimedText]
    public var words: [TimedText]

    public init(
        segments: [TimedText],
        words: [TimedText]
    ) {
        self.segments = segments
        self.words = words
    }
}
