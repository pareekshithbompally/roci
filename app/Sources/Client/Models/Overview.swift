import Foundation

/// The Agenda's Overview, every section as Rust decided and ordered it.
public struct Overview: Sendable, Hashable {
    /// Routines' results with something to approve, newest first.
    public var toApprove: [RoutineRun]
    /// Their other results not opened yet, newest first.
    public var newResults: [RoutineRun]
    /// The user's open to-dos past their day, the oldest first.
    public var late: [TodoItem]
    /// The user's open to-dos due today, those with a time first.
    public var dueToday: [TodoItem]
    /// Meetings stopped at a failed step, newest first.
    public var failed: [Meeting]
    /// Open to-dos others own, one group per owner, the soonest due first.
    public var waiting: [WaitingOn]
    /// What the last week's meetings discussed most.
    public var discussed: [Entity]
    /// Late to-dos, meetings that failed and routines that wait: the sidebar's count.
    public var needsYou: Int
    public var calendar: CalendarReach
    /// The next meeting that hasn't ended, and who it is with.
    public var next: NextUp?
    /// Today's meetings after the next one.
    public var laterToday: [UpcomingEvent]
    /// The meetings from tomorrow to the week's end, soonest first.
    public var thisWeek: [UpcomingEvent]
    /// When to read the Overview again: a meeting's offer opens or closes, or one ends.
    public var nextChangeAt: Date?

    public init(
        toApprove: [RoutineRun] = [], newResults: [RoutineRun] = [], late: [TodoItem] = [],
        dueToday: [TodoItem] = [], failed: [Meeting] = [],
        waiting: [WaitingOn] = [], discussed: [Entity] = [], needsYou: Int = 0, calendar: CalendarReach = .shown,
        next: NextUp? = nil,
        laterToday: [UpcomingEvent] = [], thisWeek: [UpcomingEvent] = [], nextChangeAt: Date? = nil
    ) {
        self.toApprove = toApprove
        self.newResults = newResults
        self.late = late
        self.dueToday = dueToday
        self.failed = failed
        self.waiting = waiting
        self.discussed = discussed
        self.needsYou = needsYou
        self.calendar = calendar
        self.next = next
        self.laterToday = laterToday
        self.thisWeek = thisWeek
        self.nextChangeAt = nextChangeAt
    }
}

/// Whether the week's meetings could be shown.
public enum CalendarReach: Sendable, Hashable {
    case shown
    /// The Calendar integration is off.
    case off
    /// The calendar couldn't be read; the Calendar tab says why.
    case unread
}

/// Someone's open to-dos for the user to wait on.
public struct WaitingOn: Sendable, Hashable, Identifiable {
    /// Who it is as Roci knows them, else the name the to-do gives.
    public var owner: String
    /// Their page, when Roci knows them.
    public var entityId: String?
    public var todos: [TodoItem]
    public var id: String { entityId ?? owner }

    public init(owner: String, entityId: String? = nil, todos: [TodoItem]) {
        self.owner = owner
        self.entityId = entityId
        self.todos = todos
    }
}

/// The next meeting and the people Roci knows in it.
public struct NextUp: Sendable, Hashable {
    public var meeting: UpcomingEvent
    /// It starts today, or is under way.
    public var isToday: Bool
    public var briefs: [PersonBrief]

    public init(meeting: UpcomingEvent, isToday: Bool, briefs: [PersonBrief] = []) {
        self.meeting = meeting
        self.isToday = isToday
        self.briefs = briefs
    }
}
