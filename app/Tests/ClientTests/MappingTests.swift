import Bindings
import Foundation
import Testing

@testable import Client
@testable import BackendClients

@Suite struct MappingTests {
    @Test func emptySessionItemIsDropped() {
        #expect(SessionItem(Bindings.SessionItem(kind: .meeting, meeting: nil, chat: nil)) == nil)
        let chat = Bindings.SessionItem(
            kind: .chat, meeting: nil, chat: ChatIndexRow(id: "c", title: "T", lastMessageAt: 5, messageCount: 2))
        #expect(SessionItem(chat)?.id == "chat:c")
    }
}
