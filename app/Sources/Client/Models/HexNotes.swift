import Foundation

public struct HexNotes: Sendable, Hashable {
    public var title: String
    public var summary: String

    public init(
        title: String,
        summary: String
    ) {
        self.title = title
        self.summary = summary
    }
}
