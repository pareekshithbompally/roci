import Bindings
import Foundation

extension ChatMessage {
    init(_ value: Bindings.ChatMessageRow) {
        self.init(
            id: value.id,
            seq: Int(value.seq),
            role: value.role,
            text: value.text,
            provider: value.provider,
            model: value.model,
            data: value.data,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
