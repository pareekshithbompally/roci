import Bindings
import Foundation

extension Chat {
    init(_ value: Bindings.ChatSessionResult) {
        self.init(
            id: value.id,
            title: value.title,
            meetingId: value.meetingId,
            lastMessageAt: Date(unixMs: value.lastMessageAt),
            messages: value.messages.map(ChatMessage.init)
        )
    }
}
