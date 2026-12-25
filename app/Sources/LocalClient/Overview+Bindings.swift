import Bindings
import Client
import Foundation

extension Overview {
    init(_ value: Bindings.Overview) {
        self.init(
            toApprove: value.toApprove.map(RoutineRun.init), newResults: value.newResults.map(RoutineRun.init),
            late: value.late.map(TodoItem.init),
            dueToday: value.dueToday.map(TodoItem.init),
            failed: value.failed.map(Meeting.init), waiting: value.waiting.map(WaitingOn.init),
            discussed: value.discussed.map(Entity.init), needsYou: Int(value.needsYou),
            calendar: CalendarReach(value.calendar), next: value.next.map(NextUp.init),
            laterToday: value.laterToday.map(UpcomingEvent.init), thisWeek: value.thisWeek.map(UpcomingEvent.init),
            nextChangeAt: value.nextChangeAt.map(Date.init(unixMs:)))
    }
}

extension CalendarReach {
    init(_ value: Bindings.CalendarReach) {
        switch value {
        case .shown: self = .shown
        case .off: self = .off
        case .unread: self = .unread
        }
    }
}

extension WaitingOn {
    init(_ value: Bindings.WaitingOn) {
        self.init(owner: value.owner, entityId: value.entityId, todos: value.todos.map(TodoItem.init))
    }
}

extension NextUp {
    init(_ value: Bindings.NextUp) {
        self.init(
            meeting: UpcomingEvent(value.meeting), isToday: value.isToday, briefs: value.briefs.map(PersonBrief.init))
    }
}
