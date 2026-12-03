import Bindings
import Foundation

extension TodoInput {
    init(_ value: Bindings.TodoUpsertInput) {
        self.init(
            id: value.id,
            meetingId: value.meetingId,
            text: value.text,
            owner: value.owner,
            dueDate: value.dueDate,
            completed: value.completed,
            source: value.source,
            createdAt: value.createdAt.map { Date(unixMs: $0) }
        )
    }

    var bindings: Bindings.TodoUpsertInput {
        Bindings.TodoUpsertInput(
            id: id,
            meetingId: meetingId,
            text: text,
            owner: owner,
            dueDate: dueDate,
            completed: completed,
            source: source,
            createdAt: createdAt.map { $0.unixMs }
        )
    }
}
