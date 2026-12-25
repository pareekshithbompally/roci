import Bindings
import Client
import Foundation

extension ChatMessagePage {
    init(_ value: Bindings.ChatMessagePage) {
        self.init(
            messages: value.messages.map(ChatMessage.init), oldestSeq: value.oldestSeq, hasOlder: value.hasOlder)
    }
}
