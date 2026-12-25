import Bindings
import Client
import Foundation

extension McpServer {
    init(_ value: Bindings.McpServerInfo) {
        self.init(
            name: value.name,
            title: value.title,
            version: value.version,
            icon: value.icon,
            iconDark: value.iconDark,
            websiteUrl: value.websiteUrl
        )
    }
}
