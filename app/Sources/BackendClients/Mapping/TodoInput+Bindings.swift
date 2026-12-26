import Bindings
import Client
import Foundation

extension TodoInput {
    init(_ value: Bindings.TodoUpsertInput) {
        self.init(
            id: value.id,
            meetingId: value.meetingId,
            text: value.text,
            owner: value.owner,
            due: value.due.map(TodoDue.init),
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
            due: due?.bindings,
            completed: completed,
            source: source,
            createdAt: createdAt.map { $0.unixMs }
        )
    }
}
