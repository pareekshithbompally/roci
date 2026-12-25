import Bindings
import Client
import Foundation

extension McpApprovalRequest {
    init(_ value: Bindings.McpApprovalRequest) {
        self.init(
            callId: value.callId,
            toolName: value.toolName,
            serverName: value.serverName,
            offeredAs: value.offeredAs,
            argsPreview: value.argsPreview
        )
    }
}
