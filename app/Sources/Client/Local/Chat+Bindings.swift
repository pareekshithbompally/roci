import Bindings
import Foundation

extension Chat {
    init(_ value: Bindings.ChatThread) {
        self.init(
            id: value.id,
            title: value.title,
            meetingId: value.meetingId,
            lastMessageAt: Date(unixMs: value.lastMessageAt),
            messages: value.messages.map(ChatMessage.init),
            model: value.model.map(ModelRef.init),
            proposals: value.proposals.map(ApprovalRequest.init)
        )
    }
}
