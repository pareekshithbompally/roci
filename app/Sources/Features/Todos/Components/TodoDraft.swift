import Client
import Foundation

/// The New / Edit To-do form's fields, as Reminders lays them out: the title, Date and Time switches, the meeting.
public struct TodoDraft: Equatable, Sendable {
    /// The to-do being edited; nil for a new one.
    public var id: String?
    public var text = ""
    public var hasDate = false
    public var hasTime = false
    /// The day, and the time when `hasTime`; a new one starts today at 9:00.
    public var date: Date
    public var meetingId: String?
    /// What editing keeps as it was (not a field of the form).
    var kept: TodoItem?

    public init(meetingId: String? = nil, now: Date = Date()) {
        self.meetingId = meetingId
        date = Calendar.current.date(bySettingHour: 9, minute: 0, second: 0, of: now) ?? now
    }

    public init(_ item: TodoItem) {
        self.init(meetingId: item.meetingId)
        id = item.id
        text = item.text
        kept = item
        if let due = item.due, let day = due.date {
            hasDate = true
            hasTime = due.time != nil
            date = hasTime ? day : Calendar.current.date(bySettingHour: 9, minute: 0, second: 0, of: day) ?? day
        }
    }

    public var isNew: Bool { id == nil }
    public var canSave: Bool { !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    /// What saving writes; an edit keeps its owner, completion, source and creation.
    func input(newId: String) -> TodoInput {
        TodoInput(
            id: id ?? newId, meetingId: meetingId, text: text.trimmingCharacters(in: .whitespacesAndNewlines),
            owner: kept?.owner, due: hasDate ? TodoDue(date, hasTime: hasTime) : nil, completed: kept?.completed,
            source: kept?.source, createdAt: kept?.createdAt)
    }
}
