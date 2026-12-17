import Bindings
import Foundation

extension EntityDetail {
    init(_ value: Bindings.EntityDetail) {
        self.init(
            entity: Entity(value.entity),
            otherNames: value.otherNames,
            facts: value.facts,
            factCount: Int(value.factCount),
            openTodos: value.openTodos.map(TodoItem.init),
            openTodoCount: Int(value.openTodoCount),
            relations: value.relations.map(EntityRelation.init),
            relationCount: Int(value.relationCount),
            meetings: value.meetings.map(MeetingRef.init)
        )
    }
}
