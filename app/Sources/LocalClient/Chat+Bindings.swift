import Bindings
import Client
import Foundation

extension Chat {
    init(_ value: Bindings.ChatThread) {
        self.init(
            id: value.id,
            title: value.title,
            meetingId: value.meetingId,
            lastMessageAt: Date(unixMs: value.lastMessageAt),
            model: value.model.map(ModelRef.init),
            run: value.run.map(RoutineRun.init)
        )
    }
}
