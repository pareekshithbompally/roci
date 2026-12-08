import Foundation

/// What a to-do or memory approval proposes.
public struct Proposal: Sendable, Hashable {
    public enum Kind: Sendable, Hashable {
        case todo, memory
    }

    /// Delete is a to-do's, forget a memory's.
    public enum Action: Sendable, Hashable {
        case create, update, delete, forget
    }

    public var kind: Kind
    public var action: Action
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

    public init(
        kind: Kind,
        action: Action,
        text: String,
        originalText: String? = nil,
        dueDate: String? = nil,
        reminderAt: Date? = nil,
        owner: String? = nil,
        done: Bool? = nil,
        meetingTitle: String? = nil,
        aboutName: String? = nil,
        aboutKind: String? = nil
    ) {
        self.kind = kind
        self.action = action
        self.text = text
        self.originalText = originalText
        self.dueDate = dueDate
        self.reminderAt = reminderAt
        self.owner = owner
        self.done = done
        self.meetingTitle = meetingTitle
        self.aboutName = aboutName
        self.aboutKind = aboutKind
    }
}
