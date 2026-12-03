import Foundation

public struct McpApprovalRequest: Sendable, Hashable {
    public var callId: String
    public var toolName: String
    public var serverName: String
    public var argsPreview: String

    public init(
        callId: String,
        toolName: String,
        serverName: String,
        argsPreview: String
    ) {
        self.callId = callId
        self.toolName = toolName
        self.serverName = serverName
        self.argsPreview = argsPreview
    }
}
