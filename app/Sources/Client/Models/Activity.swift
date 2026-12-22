import Foundation

/// What a live task is about, in the old tray's order (Rust sorts).
public enum ActivityKind: Sendable, Hashable {
    case recording, processing, `import`, download, indexing, routine
}

/// Where a task's work is.
public enum ActivityStatus: Sendable, Hashable {
    case active, waiting, failed, complete, cancelled

    /// Finished: Clear Finished takes it away.
    public var isSettled: Bool { self == .failed || self == .complete || self == .cancelled }
}

/// The step a task is at, which the row words.
public enum ActivityStage: Sendable, Hashable {
    case recording, paused, transcribing, summarizing, importing, downloading, indexing, running
}

/// What a task's buttons do, Stop last.
public enum ActivityAction: Sendable, Hashable {
    case pause, resume, stop, cancel, retry, open
}

/// `done` of `total`: chunks, passages, sources or bytes.
public struct ActivityCount: Sendable, Hashable {
    public var done: Int
    public var total: Int

    public init(done: Int, total: Int) {
        self.done = done
        self.total = total
    }
}

/// One live task (Rust keeps the list).
public struct ActivityItem: Sendable, Hashable, Identifiable {
    public var id: String
    /// The meeting, model, file or run id the actions act on; empty for the index.
    public var subjectId: String
    public var kind: ActivityKind
    public var status: ActivityStatus
    public var stage: ActivityStage
    /// A meeting's title, a model's or a file's name; empty for the index.
    public var title: String
    public var step: ActivityCount?
    public var bytes: ActivityCount?
    public var percent: Int?
    public var failure: String?
    public var actions: [ActivityAction]

    public init(
        id: String, subjectId: String, kind: ActivityKind, status: ActivityStatus, stage: ActivityStage, title: String,
        step: ActivityCount? = nil, bytes: ActivityCount? = nil, percent: Int? = nil, failure: String? = nil,
        actions: [ActivityAction] = []
    ) {
        self.id = id
        self.subjectId = subjectId
        self.kind = kind
        self.status = status
        self.stage = stage
        self.title = title
        self.step = step
        self.bytes = bytes
        self.percent = percent
        self.failure = failure
        self.actions = actions
    }
}

/// The activity button's reading of the list.
public struct ActivitySummary: Sendable, Hashable {
    public var count: Int
    /// Some task isn't finished: the button shows it running.
    public var running: Bool
    public var failed: Bool

    public init(count: Int = 0, running: Bool = false, failed: Bool = false) {
        self.count = count
        self.running = running
        self.failed = failed
    }
}

/// The list as the app reads it: rows in order and their summary, from one moment.
public struct ActivityView: Sendable, Hashable {
    public var items: [ActivityItem]
    public var summary: ActivitySummary

    public init(items: [ActivityItem] = [], summary: ActivitySummary = ActivitySummary()) {
        self.items = items
        self.summary = summary
    }
}
