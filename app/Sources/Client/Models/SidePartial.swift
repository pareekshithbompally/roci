import Foundation

public struct SidePartial: Sendable, Hashable {
    public var source: Speaker
    public var text: String

    public init(
        source: Speaker,
        text: String
    ) {
        self.source = source
        self.text = text
    }
}
