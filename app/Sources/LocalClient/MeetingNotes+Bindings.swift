import Bindings
import Client
import Foundation

extension MeetingNotes {
    init(_ value: Bindings.MeetingNotes) {
        self.init(text: value.text, updatedAt: value.updatedAt.map { Date(unixMs: $0) })
    }
}
