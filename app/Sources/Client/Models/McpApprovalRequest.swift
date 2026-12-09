import Foundation

public struct McpApprovalRequest: Sendable, Hashable {
    public var callId: String
    public var toolName: String
    public var serverName: String
    /// The name its call row has (`ToolCall.name`): unique in the reply.
    public var offeredAs: String
    public var argsPreview: String

    public init(
        callId: String,
        toolName: String,
        serverName: String,
        offeredAs: String,
        argsPreview: String
    ) {
        self.callId = callId
        self.toolName = toolName
        self.serverName = serverName
        self.offeredAs = offeredAs
        self.argsPreview = argsPreview
    }
}
