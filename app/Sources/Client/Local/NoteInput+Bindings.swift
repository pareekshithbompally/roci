import Bindings
import Foundation

extension NoteInput {
    init(_ value: Bindings.NoteUpsertInput) {
        self.init(
            id: value.id,
            meetingId: value.meetingId,
            text: value.text,
            createdAt: value.createdAt.map { Date(unixMs: $0) }
        )
    }

    var bindings: Bindings.NoteUpsertInput {
        Bindings.NoteUpsertInput(
            id: id,
            meetingId: meetingId,
            text: text,
            createdAt: createdAt.map { $0.unixMs }
        )
    }
}
