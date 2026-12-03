import Bindings
import Foundation

extension ApprovalRequest {
    init(_ value: Bindings.ApprovalRequest) {
        self.init(
            approvalId: value.approvalId,
            sessionId: value.sessionId,
            kind: value.kind,
            proposalJson: value.proposalJson
        )
    }
}
