import Bindings
import Client
import Foundation

extension MeetingRef {
    init(_ value: Bindings.MeetingRef) {
        self.init(
            id: value.id,
            title: value.title,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
