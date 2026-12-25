import Bindings
import Client
import Foundation

extension McpTool {
    init(_ value: Bindings.McpToolInfo) {
        self.init(
            name: value.name,
            description: value.description,
            inputSchema: value.inputSchema,
            server: value.server,
            destructive: value.destructive,
            appOnly: value.appOnly
        )
    }
}
