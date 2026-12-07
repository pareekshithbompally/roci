import Client
import Foundation
import Testing
import UI

@testable import Features

@MainActor @Suite struct ChatViewModelTests {
    /// Sends `text` and waits for the reply to finish.
    private func send(_ text: String, on model: ChatViewModel) async {
        model.draft = text
        model.send()
        while model.isStreaming { await Task.yield() }
    }

    @Test func sendingStreamsAReplyAndNamesTheChat() async {
        let client = MockClient()
        let model = ChatViewModel(client: client)
        var created: String?
        model.onCreated = { created = $0 }
        await model.start()
        await send("hello", on: model)
        #expect(model.sessionId != nil)
        #expect(created == model.sessionId)
        #expect(model.turns.map(\.isUser) == [true, false])
        #expect(model.turns.last?.text == "You said: hello")
        #expect(model.draft.isEmpty)
        #expect(model.isModelLocked)
        model.stop()
    }

    @Test func toolCallsReasoningAndSourcesAreKept() async {
        let client = MockClient()
        client.update {
            $0.chatScript = [
                .reasoningDelta("Looking"), .toolCall(ToolCall(id: "c1", name: "find", inputJson: #"{"q":"x"}"#)),
                .toolCall(
                    ToolCall(
                        id: "c1", name: "find", inputJson: #"{"q":"x"}"#, state: .done,
                        output: .init(content: "1 meeting", meta: ToolResultMeta(toolName: "find", executionMs: 12)))),
                .textDelta("Found it."), .sourcesFound([WebSource(url: "https://example.com", title: "Example")]),
            ]
        }
        let model = ChatViewModel(client: client)
        await send("find x", on: model)
        let reply = model.turns.last
        #expect(reply?.text == "Found it.")
        #expect(reply?.toolCalls.first?.output?.meta?.executionMs == 12)
        #expect(reply?.toolCalls.first?.input["q"] as? String == "x")
        #expect(reply?.sources.map(\.url) == ["https://example.com"])
        #expect(reply?.parts.contains(.reasoning("Looking")) == true)
    }

    /// A reply keeps its place on screen from Send to saved and through a reload, so nothing in it is rebuilt.
    @Test func aReplyKeepsItsPlaceFromSendToSaved() async {
        let client = MockClient()
        let model = ChatViewModel(client: client)
        await model.start()
        await send("hi", on: model)
        let shown = try! #require(model.turns.last)
        let saved = try! await client.getChat(id: try! #require(model.sessionId)).messages.last
        #expect(shown.messageId == saved?.id)
        #expect(shown.text == saved?.text)
        await model.load(try! #require(model.sessionId))
        #expect(model.turns.last?.id == shown.id)
        model.stop()
    }

    /// Stopping keeps what the reply wrote: the saved reply takes its place.
    @Test func aStoppedReplyKeepsWhatItWrote() async {
        let client = MockClient()
        let partial = ChatMessage(id: "stopped-reply", role: "model", text: "Half an", createdAt: Date())
        client.update { $0.chatScript = [.textDelta("Half an"), .stopped(partial)] }
        let model = ChatViewModel(client: client)
        await send("hi", on: model)
        #expect(model.turns.last?.text == "Half an")
        #expect(model.turns.last?.isStreaming == false)
        #expect(model.failure == nil)
    }

    /// A burst from a fast model shows at a steady reading pace, a whole word at a time, each new word fading in; it
    /// never stalls, and once the reply is done it shows whole within its finishing time.
    @Test func streamedTextShowsAtAReadingPace() {
        let live = LiveReply()
        let word = "word "
        // Under the catch-up threshold: a steady pace throughout.
        let words = String(repeating: word, count: 80)
        live.receive(.textDelta(words))
        let frame = 1.0 / 60
        var now = Date(timeIntervalSinceReferenceDate: 0)
        var shown = 0
        var still = 0
        for _ in 0..<120 {
            now += frame
            live.advance(to: now)
            let total = live.parts.first.map { if case .text(let text) = $0 { text.count } else { 0 } } ?? 0
            still = total > shown ? 0 : still + 1
            // Words show whole, so a frame may add none; a quarter second without one is a stall.
            #expect(Double(still) * frame < Motion.Reveal.longestFrame, "it stalled")
            #expect(total.isMultiple(of: word.count), "a word was cut")
            if total > shown { #expect(live.ages(of: 0, at: now).first == 0, "a new word didn't start fading in") }
            shown = total
        }
        // Two seconds at the reading pace (easing up from the least), not the model's speed.
        #expect(Double(shown) >= Motion.Reveal.minRate * 2)
        #expect(Double(shown) <= Motion.Reveal.rate * 2 + Double(word.count))
        live.finish()
        for _ in 0..<Int((Motion.Reveal.finishWithin + Motion.Reveal.fadeDuration) / frame) + 1 {
            now += frame
            live.advance(to: now)
        }
        #expect(!live.isMoving)
        #expect(live.parts == [.text(words)])
    }

    @Test func aFailedReplyShowsItsError() async {
        let client = MockClient()
        client.update { $0.failures["streamChat"] = ClientError(code: .unauthorized, detail: "401") }
        let model = ChatViewModel(client: client)
        await send("hi", on: model)
        #expect(model.failure?.recovery == .openSettings(.providers))
        #expect(model.turns.map(\.isUser) == [true])
        #expect(!model.isStreaming)
    }

    @Test func emptyDraftDoesNotSend() {
        let model = ChatViewModel(client: MockClient())
        model.draft = "   "
        #expect(!model.canSend)
        model.send()
        #expect(model.turns.isEmpty)
    }

    @Test func loadsAnExistingChat() async {
        let model = ChatViewModel(client: MockClient.demo(), sessionId: "chat-launch")
        await model.start()
        #expect(model.title == "Launch checklist")
        #expect(model.turns.count == 2)
        #expect(model.turns.last?.provider == "mock")
        model.stop()
    }

    @Test func approvalsArriveAndAreAnswered() async throws {
        let client = MockClient()
        let model = ChatViewModel(client: client)
        await model.start()
        let request = ApprovalRequest(approvalId: "a1", kind: "todo", proposalJson: "{}")
        client.send(.approvalRequested(request))
        while model.approvals.isEmpty { await Task.yield() }
        await model.answer(request, approved: true)
        #expect(model.approvals.isEmpty)
        #expect(client.state.calls.contains("answerApproval"))
        model.stop()
    }

    @Test func choosingAModelSavesItUntilTheChatAnswers() async {
        let client = MockClient.demo()
        let model = ChatViewModel(client: client)
        await model.start()
        #expect(model.selectedChoice?.label == "GPT-4.1 mini")
        let other = ModelChoice(value: "openai:o4", provider: "openai", modelId: "o4", label: "o4", ready: true)
        await model.choose(model: other)
        #expect(client.state.defaultModels.chatModel == "openai:o4")
        await send("hi", on: model)
        await model.choose(model: ModelChoice(value: "x:y", provider: "x", modelId: "y", label: "y", ready: true))
        #expect(model.selectedModel == "openai:o4")
        model.stop()
    }

    @Test func readAloudEndsWhenTheSpeechFinishes() async {
        let client = MockClient()
        let model = ChatViewModel(client: client)
        await model.start()
        await send("hi", on: model)
        let reply = try! #require(model.turns.last)
        model.toggleReadAloud(reply)
        #expect(model.readingAloud == reply.id)
        for _ in 0..<1000 where model.readingAloud != nil { await Task.yield() }
        #expect(model.readingAloud == nil)
        #expect(!model.preparingSpeech)
        model.stop()
    }

    /// A reply's work folds into runs: thinking back to back is one step, what a tool showed stands after its run,
    /// and with tool activity hidden only the thinking stays.
    @Test func replyPartsGroupIntoRuns() {
        let view = ResultView.stats(title: "T", source: .init(name: "s"), stats: [], asOf: nil)
        let shown = ToolCall(
            id: "c2", name: "show", inputJson: "{}", state: .done,
            output: .init(content: "", meta: ToolResultMeta(toolName: "show", view: view)))
        let find = ToolCall(id: "c1", name: "find", inputJson: "{}")
        let turn = ChatTurn(
            id: "r", isUser: false,
            parts: [.reasoning("a"), .reasoning("b"), .tool(find), .text("x"), .text("y"), .tool(shown)])
        let segments = turn.segments(showingTools: true)
        #expect(segments.map(\.id) == ["run-thinking-0", "text-3", "run-c2", "view-5"])
        guard case .activity(let steps) = segments[0] else { return #expect(Bool(false)) }
        #expect(steps.map(\.step) == [.thinking("a\n\nb"), .tool(find)])
        #expect(turn.segments(showingTools: false).map(\.id) == ["run-thinking-0", "text-3", "view-5"])
    }

    @Test func suggestionsComeFromTheLastReply() async {
        let client = MockClient()
        let model = ChatViewModel(client: client)
        await send("hi", on: model)
        #expect(model.suggestions.isEmpty)
        model.send(suggestion: "Tell me more")
        while model.isStreaming { await Task.yield() }
        #expect(model.turns.count == 4)
        #expect(model.turns[2].text == "Tell me more")
    }

    @Test func mentionChipsComeBackWithTheChat() async {
        let client = MockClient.demo()
        let model = ChatViewModel(client: client)
        await model.start()
        let standup = client.state.meetings["meeting-standup"]!.row
        model.mentions = [
            standup,
            Meeting(
                id: "gone", title: "Gone", status: MeetingStatus(status: "ready"),
                createdAt: .now, updatedAt: .now, categories: []),
        ]
        await send("What was decided?", on: model)
        let reopened = ChatViewModel(client: client, sessionId: model.sessionId)
        await reopened.start()
        let question = reopened.turns.first
        #expect(question?.mentionIds == ["meeting-standup", "gone"])
        #expect(question?.mentions.map(\.title) == ["Weekly standup"])
        model.stop()
        reopened.stop()
    }
}

@MainActor @Suite struct ChatOpeningTests {
    // T1: a saved chat is loading from its first frame, so it never draws the landing page.
    @Test func aSavedChatIsNeverTheLanding() async {
        let model = ChatViewModel(client: MockClient.demo(), sessionId: "chat-launch")
        #expect(model.isLoading && model.turns.isEmpty)
        await model.start()
        #expect(!model.isLoading && !model.turns.isEmpty)
        model.stop()
    }
}
