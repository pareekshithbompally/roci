import Foundation

public struct LiveEntry: Sendable, Hashable {
    public var source: Speaker
    public var startMs: Double
    public var endMs: Double
    public var text: String
    public var timed: Bool

    public init(
        source: Speaker,
        startMs: Double,
        endMs: Double,
        text: String,
        timed: Bool
    ) {
        self.source = source
        self.startMs = startMs
        self.endMs = endMs
        self.text = text
        self.timed = timed
    }
}
