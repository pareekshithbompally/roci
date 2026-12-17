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
            aboutKind: value.aboutKind,
            event: value.event.map(EventDraft.init)
        )
    }
}

extension EventDraft {
    init(_ value: Bindings.EventDraft) {
        self.init(
            original: value.original.map {
                Occurrence(eventId: $0.eventId, start: Date(unixMs: $0.startMs), end: Date(unixMs: $0.endMs))
            },
            title: value.title, start: Date(unixMs: value.startMs), end: Date(unixMs: value.endMs),
            isAllDay: value.isAllDay, location: value.location, notes: value.notes, calendarName: value.calendarName)
    }
}

extension Proposal.Kind {
    init(_ value: Bindings.ProposalKind) {
        switch value {
        case .todo: self = .todo
        case .memory: self = .memory
        case .event: self = .event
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
