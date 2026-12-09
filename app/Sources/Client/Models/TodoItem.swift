import Foundation

public struct TodoItem: Sendable, Hashable, Identifiable {
    public var id: String
    public var meetingId: String?
    public var meetingTitle: String?
    public var meetingCreatedAt: Date?
    public var text: String
    public var owner: String?
    /// When it is due; none for no date.
    public var due: TodoDue?
    /// The stored due when it names no date (old text), shown as it is.
    public var dueText: String?
    public var section: TodoSection
    public var completed: Bool
    public var source: String
    public var createdAt: Date
    public var reminder: Reminder?

    public init(
        id: String,
        meetingId: String? = nil,
        meetingTitle: String? = nil,
        meetingCreatedAt: Date? = nil,
        text: String,
        owner: String? = nil,
        due: TodoDue? = nil,
        dueText: String? = nil,
        section: TodoSection = .noDate,
        completed: Bool,
        source: String,
        createdAt: Date,
        reminder: Reminder? = nil
    ) {
        self.id = id
        self.meetingId = meetingId
        self.meetingTitle = meetingTitle
        self.meetingCreatedAt = meetingCreatedAt
        self.text = text
        self.owner = owner
        self.due = due
        self.dueText = dueText
        self.section = section
        self.completed = completed
        self.source = source
        self.createdAt = createdAt
        self.reminder = reminder
    }
}
