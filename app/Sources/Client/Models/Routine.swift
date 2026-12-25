import Foundation

/// What starts a routine.
public enum RoutineTrigger: Sendable, Hashable {
    /// On `days` (1 is Monday, 7 Sunday), at a time on this Mac's clock.
    case schedule(days: Set<Int>, hour: Int, minute: Int)
    /// This long before each calendar meeting.
    case beforeMeeting(minutes: Int)
    /// When a meeting's first summary is ready.
    case summaryReady
    case byHand
}

/// What a routine may do with a tool.
public enum ToolGrant: Sendable, Hashable, CaseIterable {
    /// It runs by itself.
    case allow
    /// Its call waits on a card.
    case ask
}

/// When a run's end is told in a notification.
public enum RoutineNotify: Sendable, Hashable, CaseIterable {
    case result, needsYou, never
}

/// A routine to save: a new one (nil id) or an edit.
public struct RoutineDraft: Sendable, Hashable {
    public var id: String?
    public var name: String
    /// Nil: `request` says it all.
    public var skillId: String?
    public var request: String?
    public var trigger: RoutineTrigger
    /// A model key; nil runs on the chat model.
    public var model: String?
    /// A built-in tool by name, a connected app's as `app/tool`; one not here isn't offered.
    public var tools: [String: ToolGrant]
    public var notify: RoutineNotify
    public var enabled: Bool

    public init(
        id: String? = nil, name: String, skillId: String?, request: String? = nil, trigger: RoutineTrigger,
        model: String? = nil, tools: [String: ToolGrant] = [:], notify: RoutineNotify = .result, enabled: Bool = true
    ) {
        self.id = id
        self.name = name
        self.skillId = skillId
        self.request = request
        self.trigger = trigger
        self.model = model
        self.tools = tools
        self.notify = notify
        self.enabled = enabled
    }
}

/// A routine's one state, as Rust decides it.
public enum RoutineStatus: Sendable, Hashable {
    case running
    /// Something it needs is missing (`Routine.missing`).
    case cantRun
    case needsApproval, failed
    /// On, while all routines are paused.
    case paused
    case on, off
}

/// Where Rust puts a routine in the list, in this order.
public enum RoutineSection: Sendable, Hashable, CaseIterable {
    /// It can't run, needs approval or failed.
    case needsYou
    case on, off
}

/// Something a routine needs that isn't there.
public enum RoutineMissing: Sendable, Hashable {
    /// Its skill is turned off.
    case skill(name: String)
    /// A connected app that is off, failed or was removed.
    case app(name: String)
    /// A tool its app no longer has, or one of this Mac's own (no app) that is off here.
    case tool(app: String?, name: String)
    /// What it was saved with can't be read: it needs editing.
    case unreadable
}

/// The list's Show filter; Rust picks the routines.
public enum RoutinesShow: Sendable, Hashable, CaseIterable {
    case all, needsYou, on, off
}

/// A routine as its row and page show it.
public struct Routine: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    /// Nil, with its name: `request` says it all.
    public var skillId: String?
    public var skillName: String?
    public var request: String?
    /// Nil when what is stored can't be read.
    public var trigger: RoutineTrigger?
    public var model: String?
    /// Nil when what is stored can't be read.
    public var tools: [String: ToolGrant]?
    public var notify: RoutineNotify
    public var enabled: Bool
    /// When its schedule next comes due, on or off.
    public var nextRunAt: Date?
    public var status: RoutineStatus
    public var section: RoutineSection
    public var missing: [RoutineMissing]
    public var lastRun: RoutineRun?

    public init(
        id: String, name: String, skillId: String?, skillName: String?, request: String? = nil,
        trigger: RoutineTrigger?, model: String? = nil, tools: [String: ToolGrant]? = [:],
        notify: RoutineNotify = .result, enabled: Bool = true, nextRunAt: Date? = nil, status: RoutineStatus = .on,
        section: RoutineSection = .on, missing: [RoutineMissing] = [], lastRun: RoutineRun? = nil
    ) {
        self.id = id
        self.name = name
        self.skillId = skillId
        self.skillName = skillName
        self.request = request
        self.trigger = trigger
        self.model = model
        self.tools = tools
        self.notify = notify
        self.enabled = enabled
        self.nextRunAt = nextRunAt
        self.status = status
        self.section = section
        self.missing = missing
        self.lastRun = lastRun
    }
}

/// A page of routines, and the id the next page starts after.
public struct RoutinePage: Sendable, Hashable {
    public var routines: [Routine]
    public var next: String?

    public init(routines: [Routine], next: String? = nil) {
        self.routines = routines
        self.next = next
    }
}

/// The routine that runs next by itself, and when.
public struct NextRoutineRun: Sendable, Hashable {
    public var name: String
    public var at: Date

    public init(name: String, at: Date) {
        self.name = name
        self.at = at
    }
}

/// What goes with a routine, for its confirmation.
public struct RoutineContents: Sendable, Hashable {
    public var runs: Int
    public var results: Int
    public var files: Int
    /// Results the user replied in: they stay, as chats.
    public var keptChats: Int

    public init(runs: Int = 0, results: Int = 0, files: Int = 0, keptChats: Int = 0) {
        self.runs = runs
        self.results = results
        self.files = files
        self.keptChats = keptChats
    }
}

/// The tools a routine's form offers, as Rust lists them.
public struct RoutineTools: Sendable, Hashable {
    /// One of the app's own.
    public struct BuiltIn: Sendable, Hashable, Identifiable {
        public var key: String
        public var available: Bool
        /// Its changes always wait for the user.
        public var alwaysAsks: Bool
        public var id: String { key }

        public init(key: String, available: Bool = true, alwaysAsks: Bool = false) {
            self.key = key
            self.available = available
            self.alwaysAsks = alwaysAsks
        }
    }

    public var builtIn: [BuiltIn]
    public var servers: [ChatToolsMenu.Server]
    /// How long before a meeting one can start, in minutes.
    public var leadMinutes: [Int]

    public init(
        builtIn: [BuiltIn] = [], servers: [ChatToolsMenu.Server] = [], leadMinutes: [Int] = [5, 10, 15, 30, 60, 120]
    ) {
        self.builtIn = builtIn
        self.servers = servers
        self.leadMinutes = leadMinutes
    }
}

/// What every routine keeps to, with the choices for each limit.
public struct RoutineSettings: Sendable, Hashable {
    public var paused: Bool
    /// Per run.
    public var maxToolCalls: Int
    /// Per run.
    public var maxMinutes: Int
    /// What all runs may cost in a day, in dollars.
    public var dailyCost: Int
    public var toolCallOptions: [Int]
    public var minuteOptions: [Int]
    public var dailyCostOptions: [Int]

    public init(
        paused: Bool = false, maxToolCalls: Int = 20, maxMinutes: Int = 10, dailyCost: Int = 2,
        toolCallOptions: [Int] = [10, 20, 40, 80], minuteOptions: [Int] = [5, 10, 20, 30],
        dailyCostOptions: [Int] = [1, 2, 5, 10, 20]
    ) {
        self.paused = paused
        self.maxToolCalls = maxToolCalls
        self.maxMinutes = maxMinutes
        self.dailyCost = dailyCost
        self.toolCallOptions = toolCallOptions
        self.minuteOptions = minuteOptions
        self.dailyCostOptions = dailyCostOptions
    }
}

public enum RoutineSettingsChange: Sendable, Hashable {
    case setPaused(Bool)
    case setMaxToolCalls(Int)
    case setMaxMinutes(Int)
    case setDailyCost(Int)
}

/// A routine change a chat proposed.
public struct RoutineChange: Sendable, Hashable {
    /// As it will be (for a delete, as it is); a new one has an id once Try It saved it, turned off.
    public var routine: RoutineDraft
    /// Before an update or a delete.
    public var original: RoutineDraft?
    public var skillName: String?
    /// The model it is given, by name; nil: the chat model, or the one it had.
    public var modelName: String?
    /// The skill saved with it; nil when it uses one there already.
    public var newSkill: SkillText?

    public init(
        routine: RoutineDraft, original: RoutineDraft? = nil, skillName: String?, modelName: String? = nil,
        newSkill: SkillText? = nil
    ) {
        self.routine = routine
        self.original = original
        self.skillName = skillName
        self.modelName = modelName
        self.newSkill = newSkill
    }
}
