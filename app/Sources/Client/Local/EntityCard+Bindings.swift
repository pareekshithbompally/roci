import Bindings
import Foundation

extension EntityCard {
    init(_ value: Bindings.EntityCard) {
        self.init(
            entity: Entity(value.entity),
            prominent: value.prominent,
            isSelf: value.isSelf,
            role: value.role,
            organization: value.organization,
            lastMeeting: value.lastMeeting.map(MeetingRef.init),
            line: value.line.map(Line.init),
            openTodos: Int(value.openTodos),
            lateTodos: Int(value.lateTodos)
        )
    }
}

extension EntityCard.Line {
    init(_ value: Bindings.EntityLine) {
        switch value {
        case .todo(let todo): self = .todo(TodoItem(todo))
        case .fact(let text): self = .fact(text)
        case .relation(let relation): self = .relation(EntityRelation(relation))
        }
    }
}
