import Foundation

public struct McpTool: Sendable, Hashable {
    public var name: String
    public var description: String?
    public var inputSchema: String
    public var server: String
    public var destructive: Bool
    public var appOnly: Bool

    public init(
        name: String,
        description: String? = nil,
        inputSchema: String,
        server: String,
        destructive: Bool,
        appOnly: Bool
    ) {
        self.name = name
        self.description = description
        self.inputSchema = inputSchema
        self.server = server
        self.destructive = destructive
        self.appOnly = appOnly
    }
}
