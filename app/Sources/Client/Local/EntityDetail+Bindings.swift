import Bindings
import Foundation

extension EntityDetail {
    init(_ value: Bindings.EntityDetail) {
        self.init(
            entity: Entity(value.entity),
            facts: value.facts,
            relations: value.relations.map(EntityRelation.init),
            meetings: value.meetings.map(MeetingRef.init)
        )
    }
}
