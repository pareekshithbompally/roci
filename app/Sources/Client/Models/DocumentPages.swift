import Foundation

public struct DocumentPages: Sendable, Hashable {
    public var name: String
    public var pages: [String]

    public init(
        name: String,
        pages: [String]
    ) {
        self.name = name
        self.pages = pages
    }
}
