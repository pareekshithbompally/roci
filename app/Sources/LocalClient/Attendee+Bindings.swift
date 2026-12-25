import Bindings
import Client
import Foundation

extension Attendee {
    init(_ value: Bindings.Attendee) {
        self.init(
            name: value.name,
            email: value.email,
            status: value.status,
            isOrganizer: value.isOrganizer,
            isCurrentUser: value.isCurrentUser
        )
    }

    var bindings: Bindings.Attendee {
        Bindings.Attendee(
            name: name,
            email: email,
            status: status,
            isOrganizer: isOrganizer,
            isCurrentUser: isCurrentUser
        )
    }
}
