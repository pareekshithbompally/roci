import Client
import Foundation
import Testing
import UI

@testable import Features

@MainActor @Suite struct ChatViewModelTests {
    /// Sends `text` and waits for the reply to finish.
    private func send(_ text: String, on model: ChatViewModel) async {
        model.draft = TokenText(text)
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
        #expect(model.onlyProvider != nil)
        model.stop()
    }

    @Test func toolCallsReasoningAndSourcesAreKept() async {
        let client = MockClient()
        client.update {
            $0.chatScript = [
                .reasoningDelta("Looking"),
                .toolCall(ToolCall(id: "c1", name: "roci_knowledge", arguments: [.init(name: "q", value: "x")])),
                .toolCall(
                    ToolCall(
                        id: "c1", name: "roci_knowledge", arguments: [.init(name: "q", value: "x")], state: .done,
                        output: .init(
                            content: "1 meeting", meta: ToolResultMeta(toolName: "roci_knowledge", executionMs: 12)))),
                .textDelta("Found it."), .sourcesFound([WebSource(url: "https://example.com", title: "Example")]),
            ]
        }
        let model = ChatViewModel(client: client)
        await send("find x", on: model)
        let reply = model.turns.last
        #expect(reply?.text == "Found it.")
        #expect(reply?.toolCalls.first?.output?.meta?.executionMs == 12)
        #expect(reply?.toolCalls.first?.arguments.first?.value == "x")
        #expect(reply?.sources.compactMap(\.webURL?.absoluteString) == ["https://example.com"])
        #expect(reply?.parts.contains(.reasoning("Looking")) == true)
    }

    /// A reply keeps its place on screen from Send to saved and through a reload, so nothing in it is rebuilt.
    @Test func aReplyKeepsItsPlaceFromSendToSaved() async {
        let client = MockClient()
        let model = ChatViewModel(client: client)
        await model.start()
        await send("hi", on: model)
        let shown = try! #require(model.turns.last)
        let saved = try! await client.getChatMessages(
            id: try! #require(model.sessionId), beforeSeq: nil, limit: Paging.chatPageSize
        ).messages.last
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

    /// What the reply waits on shows at once.
    @Test func whatAReplyWaitsOnShowsUntilItMovesOn() {
        let live = LiveReply(keepsTime: false)
        live.receive(.modelLoad(ModelLoad(stage: .weights, percent: 40)))
        #expect(live.load?.percent == 40)
        live.receive(.toolCallPreparing(key: "1.0", name: "web_search", activity: .init(key: "web_search")))
        let turn = ChatTurn(id: "t", isUser: false, parts: [])
        let steps = turn.segments(showingTools: true, preparing: live.preparing)
        #expect(steps.count == 1)
        #expect(turn.segments(showingTools: false, preparing: live.preparing).isEmpty)

        live.receive(.toolCallPrepared(key: "1.0"))
        live.receive(.textDelta("Found it.\n"))
        live.advance(to: Date())
        #expect(live.preparing.isEmpty)
        #expect(live.load == nil)
    }

    /// A knowledge call is titled by its action and what it worked on; one with no action yet by the tool alone.
    @Test func aKnowledgeCallIsTitledByItsAction() {
        let title = { (key: String, subject: String?) in
            ToolCallTitle.title(
                of: ToolCall(
                    id: "c", name: "roci_knowledge", activity: .init(key: key, subject: subject), state: .done))
        }
        #expect(title("roci_knowledge.find.meetings", "budget") == "Searched meetings for “budget”")
        #expect(title("roci_knowledge.read.document", "Handbook") == "Read document “Handbook”")
        #expect(title("roci_knowledge", nil) == "Looked up")
    }

    /// A tool call keeps its line from being written to running, and shows after the words before it.
    @Test func aToolCallKeepsItsPlaceFromWrittenToRunning() {
        let live = LiveReply(keepsTime: false)
        live.receive(.textDelta("Let me look. "))
        live.receive(.toolCallPreparing(key: "1.0", name: "roci_knowledge", activity: .init(key: "roci_knowledge")))
        #expect(live.preparing.isEmpty)
        var now = Date()
        for _ in 0..<10 {
            live.advance(to: now)
            now += Motion.Reveal.chunkInterval
        }
        #expect(live.preparing.count == 1)
        live.receive(.toolCallPrepared(key: "1.0"))
        now += 1
        live.advance(to: now)
        #expect(live.preparing.count == 1)
        live.receive(.toolCall(ToolCall(id: "c1", name: "roci_knowledge", arguments: [], state: .running)))
        now += 1
        live.advance(to: now)
        #expect(live.preparing.isEmpty)
        #expect(live.parts.count == 2)
    }

    /// A table before a tool call shows whole as the call comes, and its rows never fade the words above them again.
    @Test func aReplyMovesOnFromItsTextAndItsCalls() {
        let live = LiveReply(keepsTime: false)
        var now = Date()
        live.receive(.textDelta("Here it is:\n\n"))
        live.advance(to: now)
        now += 5
        live.receive(.textDelta("| A | B |\n|---|---|\n| 1 | 2 |"))
        live.receive(.toolCallPreparing(key: "1.0", name: "gone", activity: .init(key: "gone")))
        live.receive(.toolCallPrepared(key: "1.0"))
        for _ in 0..<15 {
            now += Motion.Reveal.chunkInterval
            live.advance(to: now)
        }
        #expect(live.ages(of: 0, at: now).isEmpty)
        #expect(
            live.documents[0]?.blocks == [.paragraph("Here it is:"), .table(header: ["A", "B"], rows: [["1", "2"]])])
        live.receive(.toolCallPreparing(key: "1.0", name: "roci_knowledge", activity: .init(key: "roci_knowledge")))
        live.receive(.toolCallPrepared(key: "1.0"))
        now += 1
        live.advance(to: now)
        #expect(live.preparing.map(\.name) == ["roci_knowledge"])
        live.receive(.toolCallPreparing(key: "1.1", name: "roci_todo", activity: .init(key: "roci_todo")))
        live.receive(.toolCall(ToolCall(id: "c1", name: "roci_todo", arguments: [], state: .running)))
        now += 1
        live.advance(to: now)
        #expect(live.preparing.isEmpty)
    }

    /// However its words arrive, a reply shows whole lines only, each swept in after the one before.
    @Test func streamedTextShowsAWholeLineAtATime() {
        let live = LiveReply(keepsTime: false)
        let line = String(repeating: "word ", count: 40) + "end\n"
        let reply = Array(String(repeating: line, count: 4) + "Done")
        var now = Date(timeIntervalSinceReferenceDate: 0)
        var shown = 0
        for start in stride(from: 0, to: reply.count, by: 5) {
            live.receive(.textDelta(String(reply[start..<min(start + 5, reply.count)])))
            now += 1.0 / 60
            live.advance(to: now)
            let total = Self.text(of: live).count
            #expect(total.isMultiple(of: line.count), "a line was cut")
            #expect(total - shown <= line.count, "a line came before the last was in")
            if total > shown { #expect((live.ages(of: 0, at: now).first ?? 0) < 0, "a line showed at once") }
            shown = total
        }
        live.finish()
        for _ in 0..<240 {
            now += 1.0 / 60
            live.advance(to: now)
        }
        #expect(Self.text(of: live) == String(reply))
        #expect(!live.isMoving && live.ages(of: 0, at: now).isEmpty)
    }

    /// A source cited mid-line doesn't cut the line, and a last line shows without waiting for the reply to end.
    @Test func aLineWaitsThroughItsSourcesButNotForever() {
        let live = LiveReply(keepsTime: false)
        var now = Date(timeIntervalSinceReferenceDate: 0)
        live.receive(.textDelta("It is so"))
        live.receive(.sourcesFound([WebSource(url: "https://example.com", title: "Example")]))
        live.receive(.textDelta(" today."))
        live.advance(to: now)
        #expect(live.parts.isEmpty)
        now += Motion.Reveal.lineRest
        live.advance(to: now)
        #expect(Self.text(of: live) == "It is so today.")

        // Cited at its very end, a line still ends there: the next one waits for its own.
        let cited = LiveReply(keepsTime: false)
        cited.receive(.textDelta("It is so."))
        cited.receive(.sourcesFound([WebSource(url: "https://example.com", title: "Example")]))
        cited.receive(.textDelta("\nAnd th"))
        cited.advance(to: now)
        #expect(Self.text(of: cited) == "It is so.\n")
    }

    /// Stopped mid-line, followed by a tool call, or written with Windows line ends, a reply loses nothing it wrote.
    @Test func aLineCutShortStillShows() {
        let now = Date(timeIntervalSinceReferenceDate: 0)
        let stopped = LiveReply(keepsTime: false)
        stopped.receive(.reasoningDelta("Hm"))
        stopped.receive(.textDelta("One\nHalf a li"))
        stopped.showAll()
        #expect(stopped.parts == [.reasoning("Hm"), .text("One\nHalf a li")])
        #expect(!stopped.isMoving)

        let called = LiveReply(keepsTime: false)
        called.receive(.textDelta("Let me look"))
        called.receive(.toolCall(ToolCall(id: "c1", name: "roci_knowledge", arguments: [], state: .running)))
        called.advance(to: now)
        #expect(called.parts.count == 2 && Self.text(of: called) == "Let me look")

        let blank = LiveReply(keepsTime: false)
        blank.receive(.textDelta("\n\nOne"))
        blank.advance(to: now)
        #expect(blank.parts.isEmpty, "blank lines took the waiting line's place")

        let windows = LiveReply(keepsTime: false)
        windows.receive(.textDelta("One\r\nTw"))
        windows.advance(to: now)
        #expect(Self.text(of: windows) == "One\r\n")
    }

    private static func text(of live: LiveReply) -> String {
        live.parts.map { if case .text(let text) = $0 { text } else { "" } }.joined()
    }

    @Test func aReplyEndsWithItsFollowUps() async {
        let client = MockClient()
        client.update { $0.replySuggestions = ["Tell me more", "Why?"] }
        let model = ChatViewModel(client: client)
        await send("hi", on: model)
        #expect(model.turns.last?.suggestions == ["Tell me more", "Why?"])
        #expect(model.suggestions == ["Tell me more", "Why?"])
        #expect(model.turns.last?.suggestedAt != nil)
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
        model.draft = TokenText("   ")
        #expect(!model.canSend)
        model.send()
        #expect(model.turns.isEmpty)
    }

    @Test func loadsAnExistingChat() async {
        let model = ChatViewModel(client: MockClient.demo(), sessionId: "chat-launch")
        await model.start()
        #expect(model.title == "Launch checklist")
        #expect(model.turns.count == 6)
        #expect(model.turns.last?.model?.provider == "mock")
        model.stop()
    }

    @Test func aProposalStandsInItsReplyAndKeepsItsAnswer() async throws {
        let client = MockClient.demo()
        let proposal = Proposal(kind: .todo, action: .create, text: "Ship")
        let call = ToolCall(
            id: "c1", name: "roci_todo", state: .done,
            output: .init(content: "", meta: ToolResultMeta(toolName: "roci_todo", proposal: proposal)))
        client.update {
            $0.chatMessages["chat-launch"] = [
                ChatMessage(id: "r1", role: "model", text: "", parts: [.tool(call), .text("Done?")], createdAt: Date())
            ]
        }
        let model = ChatViewModel(client: client, sessionId: "chat-launch")
        await model.start()
        let turn = try #require(model.turns.first)
        #expect(turn.segments(showingTools: false).map(\.id) == ["proposal-0", "text-1"])
        await model.answer("c1", of: turn, approved: true, edits: ProposalEdits(text: "Ship it"))
        let kept = Proposal(kind: .todo, action: .create, decision: .committed, text: "Ship it")
        #expect(model.proposalAnswers[ChatViewModel.stepKey(turn: turn.id, step: "c1")] == .settled(kept))
        model.stop()
    }

    /// A line stands only over the question whose reply ran on another model, from the moment it is asked.
    @Test func aChangeOfModelIsSaidOnceWhereItHappened() async throws {
        let client = MockClient.demo()
        let model = ChatViewModel(client: client)
        await model.start()
        await send("one", on: model)
        await send("two", on: model)
        #expect(model.modelChanges.isEmpty)

        await model.choose(value: "openai:gpt-4.1")
        #expect(model.modelChanges.isEmpty, "nothing has run on it yet")
        model.draft = TokenText("three")
        model.send()
        let asked = model.turns.last { $0.isUser }
        let question = try #require(asked).id
        #expect(model.isStreaming && Array(model.modelChanges.keys) == [question])
        while model.isStreaming { await Task.yield() }
        await send("four", on: model)
        #expect(model.modelChanges == [question: "Now using GPT-4.1"])
        #expect(model.modelName == "GPT-4.1")
        model.stop()
    }

    /// Once it has answered, a chat switches within its provider only, and keeps what was picked.
    @Test func aChatSwitchesModelsWithinItsProviderOnly() async throws {
        let client = MockClient.demo()
        let model = ChatViewModel(client: client)
        await model.start()
        #expect(model.selectedChoice?.label == "GPT-4.1 mini")
        await model.choose(value: "openai:o4-mini")
        #expect(client.state.defaultModels.chatModel == "openai:o4-mini")
        await send("hi", on: model)
        #expect(model.onlyProvider?.provider == "openai")

        // Another chat changes the default; this one, reopened, still shows and keeps its own.
        client.update { $0.defaultModels.chatModel = "anthropic:claude-haiku-4-5" }
        let reopened = ChatViewModel(client: client, sessionId: model.sessionId)
        await reopened.start()
        #expect(reopened.selectedModel == "openai:o4-mini")
        await reopened.choose(value: "anthropic:claude-sonnet-4-5")
        #expect(reopened.selectedModel == "openai:o4-mini")
        await reopened.choose(value: "openai:gpt-4.1-mini")
        #expect(reopened.selectedModel == "openai:gpt-4.1-mini")
        #expect(client.state.defaultModels.chatModel == "anthropic:claude-haiku-4-5")
        await model.prepare()
        #expect(model.selectedModel == "openai:gpt-4.1-mini")

        // The model is removed, then its provider.
        client.update { state in
            for index in state.modelChoices[.chat]!.groups.indices {
                state.modelChoices[.chat]!.groups[index].choices.removeAll { $0.value == "openai:gpt-4.1-mini" }
            }
        }
        await model.prepare()
        #expect(model.selectedIdentity == nil)
        #expect(model.modelTitle == "Choose a Model")
        client.update { $0.modelChoices[.chat]!.groups.removeAll { $0.provider == "openai" } }
        await model.prepare()
        #expect(model.selectedIdentity == nil)
        #expect(model.modelTitle == "No Model")
        model.stop()
        reopened.stop()
    }

    /// What the latest reply proposes is asked at the composer; answered, it is the reply's, where settings can be undone.
    @Test func settingsAreAskedAtTheComposerThenShownInTheReply() async throws {
        let client = MockClient.demo()
        let proposal = Proposal(
            kind: .settings, action: .update, text: "",
            settings: [
                SettingChange(section: "personalization", label: "Reply Tone", before: "Default", after: "Friendly"),
                SettingChange(section: "personalization", label: "Memory", before: "On", after: "Off"),
            ])
        let call = ToolCall(
            id: "c1", name: "roci_settings", state: .done,
            output: .init(content: "", meta: ToolResultMeta(toolName: "roci_settings", proposal: proposal)))
        client.update {
            $0.chatMessages["chat-launch"] = [
                ChatMessage(id: "r1", role: "model", text: "", parts: [.tool(call)], createdAt: Date())
            ]
        }
        let model = ChatViewModel(client: client, sessionId: "chat-launch")
        await model.start()
        let asked = try #require(model.waitingProposals.first)
        #expect(model.isAskedAtComposer(proposal, callId: "c1", of: asked.turn))
        await model.answer("c1", of: asked.turn, approved: true, edits: ProposalEdits(leftOut: [1]))
        #expect(model.waitingProposals.isEmpty)
        #expect(!model.isAskedAtComposer(proposal, callId: "c1", of: asked.turn))
        guard case .settled(let kept) = model.proposalAnswers[asked.id] else {
            Issue.record("not settled")
            return
        }
        #expect(kept.settings.map(\.leftOut) == [false, true])
        await model.undo("c1", of: asked.turn)
        guard case .settled(let undone) = model.proposalAnswers[asked.id] else {
            Issue.record("not settled")
            return
        }
        #expect(undone.decision == .undone)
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
        for _ in 0..<100 where model.readingAloud != nil { try? await Task.sleep(for: .milliseconds(20)) }
        #expect(model.readingAloud == nil)
        #expect(!model.preparingSpeech)
        model.stop()
    }

    // A change of voice is said of the reply being read, never after Stop or as the chat's own failure.
    @Test func aChangeOfVoiceIsSaidOnlyWhileAReplyIsRead() async throws {
        let client = MockClient()
        let model = ChatViewModel(client: client)
        await model.start()
        await send("hi", on: model)
        let reply = try #require(model.turns.last)
        client.send(.speechVoiceChanged(requestId: 0))
        for _ in 0..<100 { await Task.yield() }
        #expect(!model.hasChangedVoice && model.failure == nil)
        model.toggleReadAloud(reply)
        client.send(.speechVoiceChanged(requestId: 1))
        for _ in 0..<100 where !model.hasChangedVoice { try? await Task.sleep(for: .milliseconds(2)) }
        #expect(model.hasChangedVoice && model.failure == nil)
        model.stopReadingAloud()
        #expect(!model.hasChangedVoice)
        model.stop()
    }

    /// A reply's work folds into runs: thinking back to back is one step, what a tool showed stands after its run.
    @Test func replyPartsGroupIntoRuns() {
        let view = ResultView.stats(title: "T", source: .init(name: "s"), stats: [], asOf: nil)
        let shown = ToolCall(
            id: "c2", name: "roci_chart", state: .done,
            output: .init(content: "", meta: ToolResultMeta(toolName: "roci_chart", view: view)))
        let find = ToolCall(id: "c1", name: "roci_knowledge")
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

    @Test func askSendsWhatItsPageIsAbout() async {
        let client = MockClient.demo()
        let sam = client.state.entities["entity-sam"]!.entity
        let shell = ShellViewModel(client: client, appName: "App")
        await shell.entityModel(id: sam.id).reload()
        shell.startAsk(on: .entity(id: sam.id))
        let ask = shell.askChat(on: .entity(id: sam.id))!
        #expect(ask.attached.map(\.sent.reference.id) == [sam.id])
        await ask.start()
        await send("What is open?", on: ask)
        #expect(ask.attached.isEmpty)
        let reopened = ChatViewModel(client: client, sessionId: ask.sessionId)
        await reopened.start()
        #expect(reopened.turns.first?.attached.map(\.title) == [sam.name])
        ask.stop()
        reopened.stop()
    }

    /// A sentence's tokens go to Rust with their places, and come back as what they are now.
    @Test func whatASentenceNamesComesBackWithTheChat() async {
        let client = MockClient.demo()
        let model = ChatViewModel(client: client)
        await model.start()
        let gone = ShownReference(.meeting, id: "gone", label: "Gone")
        let standup = ShownReference(.meeting, id: "meeting-standup", label: "Weekly standup")
        model.draft = TokenText([.text(" Compare "), .token(standup.token), .text(" with "), .token(gone.token)])
        model.send()
        while model.isStreaming { await Task.yield() }
        let reopened = ChatViewModel(client: client, sessionId: model.sessionId)
        await reopened.start()
        let question = reopened.turns.first
        #expect(question?.text == "Compare Weekly standup with Gone")
        #expect(question?.references.map(\.isDeleted) == [false, true])
        #expect(question?.references.first?.sent.range == TextRange(start: 8, end: 22))
        #expect(question?.attached.isEmpty == true)
        model.stop()
        reopened.stop()
    }

    /// A question that never reached the chat goes again whole, its files with it.
    @Test func tryAgainKeepsAnUnsavedQuestionsFiles() async throws {
        let client = MockClient()
        let model = ChatViewModel(client: client)
        model.attach([URL(filePath: "/tmp/shot.png")])
        client.update { $0.failures["streamChat"] = ClientError(code: .unavailable, detail: "Offline") }
        await send("What is this?", on: model)
        let failed = try #require(model.turns.last)
        #expect(failed.isUser && failed.messageId == nil)
        model.retry(failed)
        while model.isStreaming { await Task.yield() }
        #expect(model.turns.count == 2 && model.turns[0].messageId != nil)
        #expect(model.turns[0].files.map(\.filename) == ["shot.png"])
    }
}

@MainActor @Suite struct RefusedQuestionTests {
    /// One Rust refuses (too many things named) is back in the composer, nothing to write again.
    @Test func aRefusedQuestionComesBackToTheComposer() async {
        let client = MockClient.demo()
        let model = ChatViewModel(client: client)
        client.update { $0.failures["streamChat"] = ClientError(code: .invalidInput, detail: "Too many") }
        let standup = ShownReference(.meeting, id: "meeting-standup", label: "Weekly standup")
        let words = TokenText([.text("Read "), .token(standup.token)])
        model.draft = words
        model.attach([URL(filePath: "/tmp/shot.png")])
        model.send()
        while model.isStreaming { await Task.yield() }
        #expect(model.draft == words)
        #expect(model.attachments.map(\.filename) == ["shot.png"])
        #expect(model.turns.isEmpty && model.failure != nil)
        model.stop()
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
