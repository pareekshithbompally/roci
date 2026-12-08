import Bindings
import Foundation

extension ApprovalRequest {
    init(_ value: Bindings.ApprovalRequest) {
        self.init(approvalId: value.approvalId, sessionId: value.sessionId, proposal: Proposal(value.proposal))
    }
}

extension Proposal {
    init(_ value: Bindings.ProposalView) {
        self.init(
            kind: Kind(value.kind),
            action: Action(value.action),
            text: value.text,
            originalText: value.originalText,
            dueDate: value.dueDate,
            reminderAt: value.reminderAt.map(Date.init(unixMs:)),
            owner: value.owner,
            done: value.done,
            meetingTitle: value.meetingTitle,
            aboutName: value.aboutName,
            aboutKind: value.aboutKind
        )
    }
}

extension Proposal.Kind {
    init(_ value: Bindings.ProposalKind) {
        switch value {
        case .todo: self = .todo
        case .memory: self = .memory
        }
    }
}

extension Proposal.Action {
    init(_ value: Bindings.ProposalAction) {
        switch value {
        case .create: self = .create
        case .update: self = .update
        case .delete: self = .delete
        case .forget: self = .forget
        }
    }
}
