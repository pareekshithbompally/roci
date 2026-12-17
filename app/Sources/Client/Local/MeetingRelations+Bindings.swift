import Bindings
import Foundation

extension MeetingRelations {
    init(_ value: Bindings.MeetingRelations) {
        self.init(
            entities: value.entities.map(Entity.init),
            shared: value.shared.map(SharedMeeting.init),
            similar: value.similar.map(MeetingRef.init)
        )
    }
}
