import Bindings
import Client
import Foundation

extension Proposal {
    init(_ value: Bindings.ProposedWrite) {
        self.init(
            kind: Kind(value.kind),
            action: Action(value.action),
            decision: Decision(value.decision),
            text: value.text,
            originalText: value.originalText,
            dueDate: value.dueDate,
            reminderAt: value.reminderAt.map(Date.init(unixMs:)),
            owner: value.owner,
            done: value.done,
            cleared: value.cleared.map(TodoField.init),
            meetingTitle: value.meetingTitle,
            aboutName: value.aboutName,
            aboutKind: value.aboutKind,
            entities: value.entities.map(EntityChange.init),
            event: value.event.map(EventDraft.init),
            settings: value.settings.map(SettingChange.init),
            skill: value.skill.map(SkillText.init),
            originalSkill: value.originalSkill.map(SkillText.init),
            routine: value.routine.map(RoutineChange.init),
            call: value.call.map { call in
                HeldCall(
                    server: call.server, arguments: call.arguments.map { .init(name: $0.name, value: $0.value) },
                    result: call.result)
            },
            problem: value.problem
        )
    }
}

extension SettingChange {
    init(_ value: Bindings.SettingChange) {
        self.init(
            section: value.section, label: value.label, before: value.before, after: value.after, runs: value.runs,
            needs: value.needs.map { NeededKey(name: $0.name, held: $0.held) }, canUndo: value.canUndo,
            leftOut: value.leftOut)
    }
}

extension ProposalEdits {
    var bindings: Bindings.ProposalEdits {
        .init(text: text, leftOut: leftOut.sorted().map(UInt32.init), keys: keys)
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
        case .entity: self = .entity
        case .event: self = .event
        case .settings: self = .settings
        case .skill: self = .skill
        case .routine: self = .routine
        case .call: self = .call
        }
    }
}

extension Proposal.TodoField {
    init(_ value: Bindings.TodoField) {
        switch value {
        case .dueDate: self = .dueDate
        case .reminderAt: self = .reminderAt
        case .owner: self = .owner
        }
    }
}

extension Proposal.Decision {
    init(_ value: Bindings.Decision) {
        switch value {
        case .proposed: self = .proposed
        case .committed: self = .committed
        case .declined: self = .declined
        case .undone: self = .undone
        }
    }
}

extension Proposal.Action {
    init(_ value: Bindings.ProposalAction) {
        switch value {
        case .create: self = .create
        case .update: self = .update
        case .delete: self = .delete
        }
    }
}
