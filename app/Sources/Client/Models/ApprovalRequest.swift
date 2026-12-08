import Foundation

/// A write a chat tool proposed, waiting on its card for the person's answer.
public struct ApprovalRequest: Sendable, Hashable, Identifiable {
    public var approvalId: String
    public var sessionId: String?
    public var proposal: Proposal

    public var id: String { approvalId }

    public init(approvalId: String, sessionId: String? = nil, proposal: Proposal) {
        self.approvalId = approvalId
        self.sessionId = sessionId
        self.proposal = proposal
    }
}
