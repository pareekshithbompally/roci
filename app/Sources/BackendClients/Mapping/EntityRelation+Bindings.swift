import Bindings
import Client
import Foundation

extension EntityRelation {
    init(_ value: Bindings.EntityRelation) {
        self.init(
            relation: value.relation,
            otherId: value.otherId,
            other: value.other,
            otherType: value.otherType,
            outgoing: value.outgoing,
            meeting: value.meeting.map(MeetingRef.init)
        )
    }
}
