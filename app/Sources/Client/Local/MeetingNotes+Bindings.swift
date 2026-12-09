import Bindings
import Foundation

extension MeetingNotes {
    init(_ value: Bindings.MeetingNotes) {
        self.init(text: value.text, formatting: value.formatting, updatedAt: value.updatedAt.map { Date(unixMs: $0) })
    }
}
