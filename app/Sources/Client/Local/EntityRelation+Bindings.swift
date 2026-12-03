import Bindings
import Foundation

extension EntityRelation {
    init(_ value: Bindings.EntityRelation) {
        self.init(
            relation: value.relation,
            other: value.other,
            otherType: value.otherType,
            outgoing: value.outgoing,
            meetingId: value.meetingId
        )
    }
}
