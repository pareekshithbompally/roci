import Foundation

public struct TimedText: Sendable, Hashable {
    public var text: String
    public var start: Double
    public var end: Double

    public init(
        text: String,
        start: Double,
        end: Double
    ) {
        self.text = text
        self.start = start
        self.end = end
    }
}
