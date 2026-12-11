import Client
import Foundation
import UI

/// Every word the To-dos screen shows.
enum TodosCopy {
    static let title = String(localized: "To-dos")
    static let search = String(localized: "Search to-dos")
    static let empty = String(localized: "To-dos from your meetings, and the ones you add, appear here.")
    static let noMatch = String(localized: "No to-dos match")
    static let noTodos = String(localized: "No To-dos")
    static let noMeetingTodos = String(localized: "No To-dos from This Meeting")
    static let meetingTodosEmpty = String(
        localized: "The summary adds this meeting’s action items here. Use ＋ to add your own.")
    static let loadFailed = String(localized: "Couldn’t load the to-dos")
    static let saveFailed = String(localized: "Couldn’t save the to-do")
    static let deleteFailed = String(localized: "Couldn’t delete the to-do")
    static let reminderFailed = String(localized: "Couldn’t set the reminder")

    static let newTodo = String(localized: "New To-do")
    static let editTodo = String(localized: "Edit To-do")
    static let add = String(localized: "Add")
    static let save = String(localized: "Save")
    static let close = String(localized: "Close")
    static let done = String(localized: "Done")
    static let markDone = String(localized: "Mark as Done")
    static let markNotDone = String(localized: "Mark as Not Done")
    static let edit = String(localized: "Edit")
    static let editEllipsis = String(localized: "Edit…")
    static let deleteQuestion = String(localized: "Delete this to-do?")
    static let deleteMessage = String(localized: "It’s deleted from this Mac, and from Reminders when it syncs there.")

    /// The form's fields.
    static let titleField = String(localized: "Title")
    static let date = String(localized: "Date")
    static let time = String(localized: "Time")
    static let meeting = String(localized: "Meeting")
    static let noMeeting = String(localized: "None")

    /// The Remind me menu.
    static let remindMe = String(localized: "Remind Me")
    static let inOneHour = String(localized: "In 1 Hour")
    static let inThreeHours = String(localized: "In 3 Hours")
    static let tomorrowMorning = String(localized: "Tomorrow at 9:00 AM")
    static let removeReminder = String(localized: "Remove Reminder")
    static func onDueDate(_ at: Date) -> String {
        String(localized: "On Due Date (\(at.formatted(date: .abbreviated, time: .shortened)))")
    }

    /// The ⋯ menu's filter.
    static let show = String(localized: "Show")
    static func show(_ show: TodoShow) -> String {
        switch show {
        case .all: String(localized: "All")
        case .open: String(localized: "Open")
        case .today: String(localized: "Today")
        case .overdue: String(localized: "Overdue")
        case .completed: String(localized: "Completed")
        }
    }

    /// The list's columns.
    static let todoColumn = String(localized: "To-do")
    static let dueColumn = String(localized: "Due")
    static let meetingColumn = String(localized: "Meeting")
    static let ownerColumn = String(localized: "Owner")
    static let reminderColumn = String(localized: "Reminder")

    static func section(_ section: TodoSection) -> String {
        switch section {
        case .overdue: String(localized: "Overdue")
        case .today: String(localized: "Today")
        case .upcoming: String(localized: "Upcoming")
        case .noDate: String(localized: "No Date")
        case .completed: String(localized: "Completed")
        }
    }

    /// "5 open · 2 done".
    static func count(open: Int, done: Int) -> String {
        String(localized: "\(open) open · \(done) done")
    }

    /// When a to-do is due: "Today", "Tomorrow, 4:00 PM", "Mon, 7 Dec"; old text as it is; empty with no date.
    static func due(_ item: TodoItem) -> String {
        guard let due = item.due, let day = due.date else { return item.dueText ?? "" }
        let calendar = Calendar.current
        let name =
            calendar.isDateInToday(day)
            ? String(localized: "Today")
            : calendar.isDateInTomorrow(day)
                ? String(localized: "Tomorrow")
                : calendar.isDateInYesterday(day)
                    ? String(localized: "Yesterday") : day.formatted(.dateTime.weekday(.abbreviated).day().month())
        guard due.time != nil else { return name }
        return "\(name), \(day.formatted(date: .omitted, time: .shortened))"
    }

    /// A to-do's details: due, reminder, then the owner and the meeting it came from, each when it has one.
    static func facts(_ item: TodoItem, showsOwner: Bool) -> [Fact] {
        let entries: [(String, String?)] = [
            (dueColumn, due(item)), (reminderColumn, reminder(item)), (ownerColumn, item.owner),
            (meetingColumn, showsOwner ? nil : item.meetingTitle),
        ]
        return entries.compactMap { label, value in
            guard let value, !value.isEmpty else { return nil }
            return Fact(label, value)
        }
    }

    /// When its reminder fires: a time today, else a day and time.
    static func reminder(_ item: TodoItem) -> String {
        guard let at = item.reminder?.fireAt, !item.completed else { return "" }
        return Calendar.current.isDateInToday(at)
            ? at.formatted(date: .omitted, time: .shortened)
            : at.formatted(.dateTime.day().month().hour().minute())
    }
}
