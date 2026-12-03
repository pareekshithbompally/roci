import Bindings
import Foundation

extension PurgeResult {
    init(_ value: Bindings.PurgeResult) {
        self.init(
            meetings: Int(value.meetings),
            chats: Int(value.chats),
            dictations: Int(value.dictations),
            assets: Int(value.assets),
            chatIds: value.chatIds,
            nextDueAt: value.nextDueAt.map { Date(unixMs: $0) }
        )
    }
}
