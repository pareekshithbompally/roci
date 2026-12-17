import Foundation

/// A to-do, memory, calendar or settings change a chat tool proposed, and what the person made of it.
public struct Proposal: Sendable, Hashable {
    public enum Kind: Sendable, Hashable {
        case todo, memory, event, settings
    }

    /// Delete is a to-do's, forget a memory's.
    public enum Action: Sendable, Hashable {
        case create, update, delete, forget
    }

    /// Committed is saved, until then nothing is; undone was saved, then put back.
    public enum Decision: Sendable, Hashable {
        case proposed, committed, declined, undone
    }

    public var kind: Kind
    public var action: Action
    public var decision: Decision
    public var text: String
    public var originalText: String?
    public var dueDate: String?
    public var reminderAt: Date?
    public var owner: String?
    public var done: Bool?
    public var meetingTitle: String?
    /// A memory's subject: its name.
    public var aboutName: String?
    /// A memory's subject: its kind (`person`, `project`, …).
    public var aboutKind: String?
    /// The calendar event as it will be (its title is `text`).
    public var event: EventDraft?
    /// The settings it changes.
    public var settings: [SettingChange]
    /// What couldn't be applied once approved.
    public var problem: String?

    public init(
        kind: Kind,
        action: Action,
        decision: Decision = .proposed,
        text: String,
        originalText: String? = nil,
        dueDate: String? = nil,
        reminderAt: Date? = nil,
        owner: String? = nil,
        done: Bool? = nil,
        meetingTitle: String? = nil,
        aboutName: String? = nil,
        aboutKind: String? = nil,
        event: EventDraft? = nil,
        settings: [SettingChange] = [],
        problem: String? = nil
    ) {
        self.kind = kind
        self.action = action
        self.decision = decision
        self.text = text
        self.originalText = originalText
        self.dueDate = dueDate
        self.reminderAt = reminderAt
        self.owner = owner
        self.done = done
        self.meetingTitle = meetingTitle
        self.aboutName = aboutName
        self.aboutKind = aboutKind
        self.event = event
        self.settings = settings
        self.problem = problem
    }
}
