import Bindings
import Client
import Foundation

extension PersonBrief {
    init(_ value: Bindings.PersonBrief) {
        self.init(
            person: Entity(value.person),
            theirTodos: value.theirTodos.map(TodoItem.init),
            yourTodos: value.yourTodos.map(TodoItem.init),
            lastMeeting: value.lastMeeting.map(MeetingRef.init),
            facts: value.facts
        )
    }
}
