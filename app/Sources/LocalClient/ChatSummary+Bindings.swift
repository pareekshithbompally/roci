import Bindings
import Client
import Foundation

extension ChatSummary {
    init(_ value: Bindings.ChatIndexRow) {
        self.init(
            id: value.id,
            title: value.title,
            lastMessageAt: Date(unixMs: value.lastMessageAt),
            messageCount: Int(value.messageCount)
        )
    }
}
