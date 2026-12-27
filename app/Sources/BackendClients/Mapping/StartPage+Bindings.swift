import Bindings
import Client
import Foundation

extension StartPage {
    init(_ value: Bindings.StartPage) {
        self.init(
            cards: value.cards.map(StartCard.init), nextChangeAt: value.nextChangeAt.map(Date.init(unixMs:)))
    }
}

extension StartCard {
    init(_ value: Bindings.StartCard) {
        switch value {
        case .meeting(let upcoming): self = .meeting(UpcomingEvent(upcoming))
        case .approval(let run): self = .approval(RoutineRun(run))
        case .result(let run): self = .result(RoutineRun(run))
        case .todo(let todo): self = .todo(TodoItem(todo))
        case .firstRecording: self = .firstRecording
        case .connectCalendar: self = .connectCalendar
        case .morningPlan(let routineId): self = .morningPlan(routineId: routineId)
        }
    }
}
