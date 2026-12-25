import Bindings
import Client
import Foundation

extension HeardName {
    init(_ value: Bindings.HeardName) {
        self.init(
            name: value.name,
            entityType: value.entityType,
            meetings: Int(value.meetings),
            lastMeeting: MeetingRef(value.lastMeeting),
            openTodos: Int(value.openTodos)
        )
    }
}
