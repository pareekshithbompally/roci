import Foundation

/// A reminder the app found in the Reminders list (EventKit's id, its link, whether it's done).
public struct FoundReminder: Sendable, Hashable {
    public var reminderId: String
    public var url: String?
    public var title: String
    public var due: DueDay?
    public var completed: Bool

    public init(reminderId: String, url: String?, title: String, due: DueDay?, completed: Bool) {
        self.reminderId = reminderId
        self.url = url
        self.title = title
        self.due = due
        self.completed = completed
    }
}

/// An all-day due date.
public struct DueDay: Sendable, Hashable {
    public var year: Int
    public var month: Int
    public var day: Int

    public init(year: Int, month: Int, day: Int) {
        self.year = year
        self.month = month
        self.day = day
    }
}

/// A reminder to create (no `reminderId`) or update, as Rust decided it.
public struct ReminderWrite: Sendable, Hashable {
    public var todoId: String
    public var reminderId: String?
    public var title: String
    /// The meeting the to-do came from; the app words the reminder's notes from it (on creation).
    public var meetingTitle: String?
    public var url: String
    public var due: DueDay?
    public var completed: Bool

    public init(
        todoId: String, reminderId: String?, title: String, meetingTitle: String?, url: String, due: DueDay?,
        completed: Bool
    ) {
        self.todoId = todoId
        self.reminderId = reminderId
        self.title = title
        self.meetingTitle = meetingTitle
        self.url = url
        self.due = due
        self.completed = completed
    }
}

/// What the app does to the Reminders list: the writes, then the deletes (reminder ids).
public struct RemindersPlan: Sendable, Hashable {
    public var listId: String
    public var writes: [ReminderWrite]
    public var deletes: [String]

    public init(listId: String, writes: [ReminderWrite] = [], deletes: [String] = []) {
        self.listId = listId
        self.writes = writes
        self.deletes = deletes
    }
}
