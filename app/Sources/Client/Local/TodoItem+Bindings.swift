import Bindings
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
            dueDate: value.dueDate,
            completed: value.completed,
            source: value.source,
            createdAt: Date(unixMs: value.createdAt),
            reminder: value.reminder.map { Reminder($0) }
        )
    }
}
