import Client
import Foundation
import Testing
import UI

@testable import Features

/// A voice conversation in a chat, on MockClient's scripted one.
@MainActor @Suite struct ConversationViewModelTests {
    private func until(_ condition: () -> Bool) async {
        for _ in 0..<1_000 where !condition() { try? await Task.sleep(for: .milliseconds(20)) }
    }

    // T1: Words nobody heard show in the chat, the chat is left without its messages, or the mic is never let go.
    @Test func aConversationsTurnsAreTheChatsAndShowOnlyWhatWasHeard() async throws {
        let client = MockClient()
        let voice = VoiceViewModel(client: client, system: PreviewSystemServices())
        let chat = ChatViewModel(client: client)
        await voice.converse(in: chat)
        #expect(voice.isShowing(in: chat) && voice.conversation.isFull)

        // The waiting line stands through a cough, and names the voice only once the reply is written.
        await until { chat.turns.last?.isUser == false }
        let asked = try #require(chat.turns.last)
        #expect(asked.isStreaming && ReplyWait(spoken: asked) == nil)
        await until { chat.turns.last?.voiceAwaitedAt != nil }
        let waited = try #require(chat.turns.last)
        #expect(waited.isStreaming && waited.text.isEmpty)
        #expect(ReplyWait(spoken: waited)?.title == ReplyWords.preparingVoice)

        await until { voice.conversation.state == .speaking && !(chat.turns.last?.text.isEmpty ?? true) }
        let id = try #require(chat.sessionId)
        let whole = try #require(client.state.chatMessages[id]?.last?.text)
        #expect(chat.turns.map(\.isUser) == [true, false])
        #expect(chat.sentQuestion == chat.turns.first?.id, "it rises as any question sent does")
        // The saved reply is whole by now: read again, the chat still shows only what was heard.
        await chat.load(id)
        let heard = try #require(chat.turns.last?.text)
        #expect(whole.hasPrefix(heard) && heard.count < whole.count)

        await voice.conversation.close()
        #expect(!voice.isShowing(in: chat))
        #expect(chat.turns.last?.text == whole)
        #expect(chat.voiceLabels.keys.contains(chat.turns[0].id))
    }

    // T1: the user's words leave the screen while their message is on its way, or it is drawn anew.
    @Test func theUsersWordsStayUntilTheyAreTheirMessage() async throws {
        let voice = VoiceViewModel(client: MockClient(), system: PreviewSystemServices())
        let chat = ChatViewModel(client: MockClient())
        await voice.converse(in: chat)
        let conversation = voice.conversation
        await until { !SpokenLine.list(conversation, in: chat).isEmpty }
        var said = 0
        while chat.turns.last?.voiceAwaitedAt == nil {
            let lines = SpokenLine.list(conversation, in: chat)
            try #require(lines.map(\.id) == ["question-1"])
            try #require(lines[0].turn.text.count >= said)
            said = lines[0].turn.text.count
            try await Task.sleep(for: .milliseconds(5))
        }
        await conversation.close()
    }

    // T1: a question that goes on after a pause shows twice, or a new one takes the place of an answered one.
    @Test func wordsJoinTheQuestionRociHasNotAnswered() {
        let question = ChatTurn(id: "a", isUser: true, parts: [.text("What did we")])
        let silent = ChatTurn(id: "b", isUser: false, parts: [])
        let heard = ChatTurn(id: "b", isUser: false, parts: [.text("It moved.")])
        let goesOn = SpokenLine.list([question, silent], hearing: "What did we decide?")
        #expect(goesOn.map(\.id) == ["question-1"] && goesOn[0].turn.text == "What did we decide?")
        #expect(goesOn[0].given == "What did we", "what was on show isn't said again")
        let next = SpokenLine.list([question, heard], hearing: "Why?")
        #expect(next.map(\.id) == ["question-1", "reply-1", "question-2"])
        #expect(next.map(\.given) == [nil, nil, ""], "only the question being heard is live")
    }
}
