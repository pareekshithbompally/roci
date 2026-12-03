import Foundation

public struct ApprovalRequest: Sendable, Hashable {
    public var approvalId: String
    public var sessionId: String?
    public var kind: String
    public var proposalJson: String

    public init(
        approvalId: String,
        sessionId: String? = nil,
        kind: String,
        proposalJson: String
    ) {
        self.approvalId = approvalId
        self.sessionId = sessionId
        self.kind = kind
        self.proposalJson = proposalJson
    }
}
