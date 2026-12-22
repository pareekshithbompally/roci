import Foundation

/// One time a routine ran, or waits to.
public struct RoutineRun: Sendable, Hashable, Identifiable {
    public enum Status: Sendable, Hashable {
        case queued, running, done, failed, stopped

        public var isLive: Bool { self == .queued || self == .running }
    }

    public var id: String
    public var routineId: String
    public var routineName: String
    public var meetingTitle: String?
    public var status: Status
    /// Nil on a done run: there was nothing to report.
    public var headline: String?
    /// Why it failed.
    public var error: ClientError?
    public var createdAt: Date
    public var startedAt: Date?
    public var finishedAt: Date?
    public var seen: Bool
    /// Its result's chat; nil before it starts, or once that was deleted.
    public var chatId: String?
    /// The proposals in it nobody has answered.
    public var waiting: Int
    /// In USD; nil when no price is known.
    public var cost: Double?

    public init(
        id: String, routineId: String, routineName: String, meetingTitle: String? = nil, status: Status = .done,
        headline: String? = nil, error: ClientError? = nil, createdAt: Date, startedAt: Date? = nil,
        finishedAt: Date? = nil, seen: Bool = true, chatId: String? = nil, waiting: Int = 0, cost: Double? = nil
    ) {
        self.id = id
        self.routineId = routineId
        self.routineName = routineName
        self.meetingTitle = meetingTitle
        self.status = status
        self.headline = headline
        self.error = error
        self.createdAt = createdAt
        self.startedAt = startedAt
        self.finishedAt = finishedAt
        self.seen = seen
        self.chatId = chatId
        self.waiting = waiting
        self.cost = cost
    }
}

/// A page of a routine's runs, newest first, and where the next resumes.
public struct RunPage: Sendable, Hashable {
    public var runs: [RoutineRun]
    public var next: ItemCursor?
    public var total: Int

    public init(runs: [RoutineRun], next: ItemCursor? = nil, total: Int) {
        self.runs = runs
        self.next = next
        self.total = total
    }
}
