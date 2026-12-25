import Bindings
import Client
import Foundation

extension ChatSaveInput {
    init(_ value: Bindings.ChatsUpsertInput) {
        self.init(
            id: value.id,
            title: value.title,
            meetingId: value.meetingId,
            lastMessageAt: Date(unixMs: value.lastMessageAt),
            messages: value.messages.map(ChatMessageInput.init),
            createdAt: value.createdAt.map { Date(unixMs: $0) },
            assetPaths: value.assetPaths
        )
    }

    var bindings: Bindings.ChatsUpsertInput {
        Bindings.ChatsUpsertInput(
            id: id,
            title: title,
            meetingId: meetingId,
            lastMessageAt: lastMessageAt.unixMs,
            messages: messages.map(\.bindings),
            createdAt: createdAt.map { $0.unixMs },
            assetPaths: assetPaths
        )
    }
}
