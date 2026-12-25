import Bindings
import Client
import Foundation

extension SharedMeeting {
    init(_ value: Bindings.SharedMeeting) {
        self.init(
            meeting: MeetingRef(value.meeting),
            names: value.names
        )
    }
}
