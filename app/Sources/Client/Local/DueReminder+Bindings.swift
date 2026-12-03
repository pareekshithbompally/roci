import Bindings
import Foundation

extension DueReminder {
    init(_ value: Bindings.ReminderDueItem) {
        self.init(
            todoId: value.todoId,
            meetingId: value.meetingId,
            todoText: value.todoText,
            meetingTitle: value.meetingTitle,
            fireAt: Date(unixMs: value.fireAt),
            notificationId: Int(value.notificationId)
        )
    }
}
