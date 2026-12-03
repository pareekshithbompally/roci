import Foundation

public struct HexEntry: Sendable, Hashable {
    public var source: String
    public var startMs: Int
    public var endMs: Int
    public var text: String

    public init(
        source: String,
        startMs: Int,
        endMs: Int,
        text: String
    ) {
        self.source = source
        self.startMs = startMs
        self.endMs = endMs
        self.text = text
    }
}
