import Foundation

public struct McpServer: Sendable, Hashable {
    public var name: String
    public var title: String?
    public var version: String?
    public var icon: String?
    public var iconDark: String?
    public var websiteUrl: String?

    public init(
        name: String,
        title: String? = nil,
        version: String? = nil,
        icon: String? = nil,
        iconDark: String? = nil,
        websiteUrl: String? = nil
    ) {
        self.name = name
        self.title = title
        self.version = version
        self.icon = icon
        self.iconDark = iconDark
        self.websiteUrl = websiteUrl
    }
}
