import Foundation

public struct ConnectedAgent: Sendable, Hashable {
    public var name: String
    public var title: String

    public init(
        name: String,
        title: String
    ) {
        self.name = name
        self.title = title
    }
}
