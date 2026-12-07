import Bindings
import Foundation

extension FoundReminder {
    var bindings: Bindings.FoundReminder {
        Bindings.FoundReminder(reminderId: reminderId, url: url, completed: completed)
    }
}

extension RemindersPlan {
    init(_ value: Bindings.RemindersPlan) {
        self.init(
            listId: value.listId,
            writes: value.writes.map { write in
                ReminderWrite(
                    reminderId: write.reminderId, title: write.title, notes: write.notes, url: write.url,
                    due: write.due.map { DueDay(year: Int($0.year), month: Int($0.month), day: Int($0.day)) },
                    completed: write.completed)
            },
            deletes: value.deletes)
    }
}
