import Bindings
import Client
import Foundation

extension FoundReminder {
    var bindings: Bindings.FoundReminder {
        Bindings.FoundReminder(
            reminderId: reminderId, url: url, title: title,
            due: due?.bindings, completed: completed)
    }
}

extension ReminderWrite {
    var bindings: Bindings.ReminderWrite {
        Bindings.ReminderWrite(
            todoId: todoId, reminderId: reminderId, title: title, meetingTitle: meetingTitle, url: url,
            due: due?.bindings, completed: completed)
    }
}

extension TodoDue {
    init(_ value: Bindings.TodoDue) {
        self.init(
            year: Int(value.year), month: Int(value.month), day: Int(value.day),
            time: value.time.map { Time(hour: Int($0.hour), minute: Int($0.minute)) })
    }

    var bindings: Bindings.TodoDue {
        Bindings.TodoDue(
            year: Int32(year), month: UInt32(month), day: UInt32(day),
            time: time.map { Bindings.DueTime(hour: UInt32($0.hour), minute: UInt32($0.minute)) })
    }
}

extension RemindersPlan {
    init(_ value: Bindings.RemindersPlan) {
        self.init(
            listId: value.listId,
            writes: value.writes.map { write in
                ReminderWrite(
                    todoId: write.todoId, reminderId: write.reminderId, title: write.title,
                    meetingTitle: write.meetingTitle, url: write.url,
                    due: write.due.map(TodoDue.init),
                    completed: write.completed)
            },
            deletes: value.deletes)
    }
}
