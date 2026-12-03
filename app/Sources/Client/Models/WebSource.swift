import Foundation

public struct WebSource: Sendable, Hashable {
    public var url: String
    public var title: String?

    public init(
        url: String,
        title: String? = nil
    ) {
        self.url = url
        self.title = title
    }
}
