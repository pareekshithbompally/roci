import Foundation

/// What the new chat page suggests, picked and ordered by Rust.
public struct StartPage: Sendable, Hashable {
    /// The most worth doing first; empty when there is nothing, or the user hid them.
    public var cards: [StartCard]
    /// When to read them again: a meeting's offer opens or closes, or one ends.
    public var nextChangeAt: Date?

    public init(cards: [StartCard] = [], nextChangeAt: Date? = nil) {
        self.cards = cards
        self.nextChangeAt = nextChangeAt
    }
}

/// One suggestion: something the user made, scheduled or asked for, or a first step in a new app.
public enum StartCard: Sendable, Hashable, Identifiable {
    case meeting(UpcomingEvent)
    /// A routine's result with something to approve.
    case approval(RoutineRun)
    /// A routine's result not opened yet.
    case result(RoutineRun)
    /// Due today.
    case todo(TodoItem)
    case firstRecording
    case connectCalendar
    /// The app's own Morning Plan, still off.
    case morningPlan(routineId: String)

    public var id: String {
        switch self {
        case .meeting(let upcoming): "meeting-\(upcoming.id)"
        case .approval(let run): "approval-\(run.id)"
        case .result(let run): "result-\(run.id)"
        case .todo(let todo): "todo-\(todo.id)"
        case .firstRecording: "first-recording"
        case .connectCalendar: "connect-calendar"
        case .morningPlan(let routineId): "morning-plan-\(routineId)"
        }
    }
}
