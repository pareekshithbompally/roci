import Bindings
import Foundation

extension ChatHit {
    init(_ value: Bindings.ChatSearchHit) {
        self.init(
            chatId: value.chatId,
            chatTitle: value.chatTitle,
            chunkText: value.chunkText,
            chunkType: value.chunkType,
            score: value.score,
            lastMessageAt: Date(unixMs: value.lastMessageAt)
        )
    }
}
