import Foundation

/// A call held for the user, with every value it would send.
public struct HeldCall: Sendable, Hashable {
    /// The connected app; nil for a tool of this Mac's own.
    public var server: String?
    public var arguments: [ToolCall.Argument]
    /// What it returned, once made.
    public var result: String?

    public init(server: String? = nil, arguments: [ToolCall.Argument] = [], result: String? = nil) {
        self.server = server
        self.arguments = arguments
        self.result = result
    }
}

/// A to-do, memory, calendar, settings, skill or routine change a chat tool proposed, and what the person made of it.
public struct Proposal: Sendable, Hashable {
    public enum Kind: Sendable, Hashable {
        case todo, memory, entity, event, settings, skill, routine
        /// A call a routine's run held for the user; its tool's name is `text`.
        case call
    }

    public enum Action: Sendable, Hashable {
        case create, update, delete
    }

    /// Committed is saved, until then nothing is; undone was saved, then put back.
    public enum Decision: Sendable, Hashable {
        case proposed, committed, declined, undone
    }

    /// What an update can take away from a to-do.
    public enum TodoField: Sendable, Hashable {
        case dueDate, reminderAt, owner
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
    /// What a to-do's update takes away.
    public var cleared: [TodoField]
    public var meetingTitle: String?
    /// A memory's subject: its name.
    public var aboutName: String?
    /// A memory's subject: its kind (`person`, `project`, …).
    public var aboutKind: String?
    /// The changes to cards; one alone has its name as `text`.
    public var entities: [EntityChange]
    /// The calendar event as it will be (its title is `text`).
    public var event: EventDraft?
    /// The settings it changes.
    public var settings: [SettingChange]
    /// The skill as it will be (its name is `text`), and as it was before an update or a delete.
    public var skill: SkillText?
    public var originalSkill: SkillText?
    public var routine: RoutineChange?
    public var call: HeldCall?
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
        cleared: [TodoField] = [],
        meetingTitle: String? = nil,
        aboutName: String? = nil,
        aboutKind: String? = nil,
        entities: [EntityChange] = [],
        event: EventDraft? = nil,
        settings: [SettingChange] = [],
        skill: SkillText? = nil,
        originalSkill: SkillText? = nil,
        routine: RoutineChange? = nil,
        call: HeldCall? = nil,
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
        self.cleared = cleared
        self.meetingTitle = meetingTitle
        self.aboutName = aboutName
        self.aboutKind = aboutKind
        self.entities = entities
        self.event = event
        self.settings = settings
        self.skill = skill
        self.originalSkill = originalSkill
        self.routine = routine
        self.call = call
        self.problem = problem
    }
}
