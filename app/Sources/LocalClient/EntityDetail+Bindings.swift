import Bindings
import Client
import Foundation

extension EntityDetail {
    init(_ value: Bindings.EntityDetail) {
        self.init(
            entity: Entity(value.entity),
            profile: EntityProfile(value.profile),
            facts: value.facts,
            factCount: Int(value.factCount),
            memoryCount: Int(value.memoryCount),
            openTodos: value.openTodos.map(TodoItem.init),
            openTodoCount: Int(value.openTodoCount),
            yourTodos: value.yourTodos.map(TodoItem.init),
            yourTodoCount: Int(value.yourTodoCount),
            lastMeeting: value.lastMeeting.map(MeetingRef.init),
            belongsTo: value.belongsTo.map(EntityRelation.init),
            relations: value.relations.map(EntityRelation.init),
            relationCount: Int(value.relationCount),
            meetings: value.meetings.map(MeetingRef.init)
        )
    }
}
