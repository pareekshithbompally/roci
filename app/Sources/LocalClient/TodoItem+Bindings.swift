import Bindings
import Client
import Foundation

extension TodoItem {
    init(_ value: Bindings.TodoWithReminder) {
        self.init(
            id: value.id,
            meetingId: value.meetingId,
            meetingTitle: value.meetingTitle,
            meetingCreatedAt: value.meetingCreatedAt.map { Date(unixMs: $0) },
            text: value.text,
            owner: value.owner,
            due: value.due.map(TodoDue.init),
            dueText: value.dueText,
            section: TodoSection(value.section),
            completed: value.completed,
            source: value.source,
            createdAt: Date(unixMs: value.createdAt),
            reminder: value.reminder.map { Reminder($0) }
        )
    }
}

extension TodoSection {
    init(_ value: Bindings.TodoSection) {
        switch value {
        case .overdue: self = .overdue
        case .today: self = .today
        case .upcoming: self = .upcoming
        case .noDate: self = .noDate
        case .completed: self = .completed
        }
    }
}

extension TodoShow {
    var bindings: Bindings.TodoShow {
        switch self {
        case .all: .all
        case .open: .open
        case .today: .today
        case .overdue: .overdue
        case .completed: .completed
        }
    }
}
