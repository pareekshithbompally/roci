import Bindings
import Client
import Foundation

extension ChatMessageInput {
    init(_ value: Bindings.ChatMessageInput) {
        self.init(
            id: value.id,
            role: value.role,
            text: value.text,
            provider: value.provider,
            model: value.model,
            data: value.data,
            createdAt: Date(unixMs: value.createdAt)
        )
    }

    var bindings: Bindings.ChatMessageInput {
        Bindings.ChatMessageInput(
            id: id,
            role: role,
            text: text,
            provider: provider,
            model: model,
            data: data,
            createdAt: createdAt.unixMs
        )
    }
}
