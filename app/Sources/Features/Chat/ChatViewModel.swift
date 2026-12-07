import Client
import Foundation
import Observation
import UI
import UniformTypeIdentifiers

/// A chat: its messages, the reply streaming in, the composer, the model picker, and the approvals the model asks for.
@Observable @MainActor
public final class ChatViewModel {
    public let client: any BackendClient
    public private(set) var sessionId: String?
    /// The meeting this chat is about (a meeting's chat panel).
    public let meetingId: String?
    public private(set) var title = ""
    public private(set) var turns: [ChatTurn] = []
    public private(set) var isLoading = false
    public private(set) var isStreaming = false
    /// The reply failed: shown under the conversation with its recovery.
    public private(set) var failure: ClientError?

    public var draft = ""
    public var mentions: [Meeting] = []
    /// Files to send with the next question.
    public var attachments: [ChatAttachment] = []
    public var reasoningEffort: ReasoningEffort = .providerDefault
    public private(set) var modelChoices = ModelChoices(groups: [], needsSetup: [])
    public private(set) var selectedModel: String?
    /// To-do and memory proposals waiting for an answer.
    public private(set) var approvals: [ApprovalRequest] = []
    /// MCP tool calls waiting for permission, oldest first.
    public private(set) var mcpApprovals: [McpApprovalRequest] = []
    /// A local model loading before the reply can start.
    public private(set) var loadingModel = false

    /// The work sections the user opened (thinking, tool calls, runs), by `thoughtKey(turn:step:)`.
    public var openThoughts: Set<String> = []
    /// The landing page's greeting, picked once per chat.
    public let greeting = ChatViewModel.greetings.randomElement() ?? ""
    /// The composer's hint, picked once per chat.
    public let placeholder = ChatViewModel.hints.randomElement() ?? ""

    /// The reply being read aloud, and whether its voice is still getting ready.
    public private(set) var readingAloud: String?
    public private(set) var preparingSpeech = false
    private var speechRequest: UInt64 = 0

    /// Called when a new chat gets its id, so the window can show it as that chat.
    public var onCreated: ((String) -> Void)?

    private var streaming: Task<Void, Never>?
    /// The reply being streamed, to stop it; and whether Stop came before its stream opened.
    private var activeReply: ChatReply?
    private var stopRequested = false
    private var listening: Task<Void, Never>?
    /// Streamed events not shown yet: text is revealed a little each frame, so bursts read as steady motion.
    private var pending: [ChatEvent] = []
    private var revealing: Task<Void, Never>?

    /// One frame of the reveal.
    static let frame: Duration = .milliseconds(16)
    /// Waiting text is shown over about this many frames, however it arrived.
    static let revealFrames = 8
    /// The least text a frame reveals.
    static let minimumReveal = 2

    static let greetings = [
        String(localized: "Ready to explore some new ideas?"), String(localized: "What’s on your mind today?"),
        String(localized: "Let’s dive into something new!"), String(localized: "What shall we discover right now?"),
        String(localized: "Tell me what you’re seeking"), String(localized: "Where would you like to start?"),
        String(localized: "I’m listening, go ahead!"), String(localized: "Ready when you are!"),
        String(localized: "How can I help?"),
    ]

    static let hints = [
        String(localized: "Ask anything…"), String(localized: "Type @ to add meeting context"),
        String(localized: "Press ⌘L to jump here"), String(localized: "Ask about your meetings…"),
    ]

    /// The key of a work section's open state: its turn's identity on screen and the step.
    public static func thoughtKey(turn: String, step: String) -> String { "\(turn):\(step)" }

    public init(client: any BackendClient, sessionId: String? = nil, meetingId: String? = nil) {
        self.client = client
        self.sessionId = sessionId
        self.meetingId = meetingId
        // A saved chat is loading from its first frame: it never shows as the landing page.
        isLoading = sessionId != nil
    }

    /// The chat has answered: its model stays the one it started with.
    public var isModelLocked: Bool { turns.contains { !$0.isUser && $0.error == nil } }

    public var canSend: Bool {
        !draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && !isStreaming
    }

    /// The last reply's follow-up suggestions.
    public var suggestions: [String] {
        guard !isStreaming, let last = turns.last, !last.isUser else { return [] }
        return last.suggestions
    }

    public func start() async {
        // Listening first, so nothing sent while the chat loads (a model loading, an approval) is missed.
        if listening == nil {
            let events = client.events()
            listening = Task { [weak self] in
                for await event in events {
                    self?.receive(event)
                }
            }
        }
        // The messages, the model menu beside them.
        async let models: Void = loadModels()
        if let sessionId, !isStreaming { await load(sessionId) }
        await models
    }

    public func stop() {
        listening?.cancel()
        listening = nil
    }

    // MARK: Sending

    public func send() {
        guard canSend else { return }
        let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        draft = ""
        send(text)
    }

    /// Sends a follow-up suggestion as the next message.
    public func send(suggestion: String) {
        guard !isStreaming else { return }
        send(suggestion)
    }

    private func send(_ text: String) {
        failure = nil
        var question = ChatTurn(id: "question-\(UUID().uuidString)", isUser: true, parts: [.text(text)])
        question.mentions = mentions
        if !mentions.isEmpty { question.parts.append(.mentions(mentions.map(\.id))) }
        question.parts += attachments.map {
            .file(AttachedFile(path: $0.path, filename: $0.filename, mediaType: $0.mediaType))
        }
        var reply = ChatTurn(id: "reply-\(UUID().uuidString)", isUser: false, parts: [])
        reply.isStreaming = true
        turns.append(question)
        turns.append(reply)
        let input = ChatInput(
            sessionId: sessionId, text: text, meetingId: meetingId, mentionedMeetingIds: mentions.map(\.id),
            reasoningEffort: reasoningEffort, attachments: attachments)
        mentions = []
        attachments = []
        isStreaming = true
        stopRequested = false
        let turnIds = (question: question.id, reply: reply.id)
        streaming = Task { [weak self] in
            await self?.stream(input, turnIds: turnIds)
        }
    }

    /// Adds files picked or dropped in the composer.
    public func attach(_ urls: [URL]) {
        for url in urls where !attachments.contains(where: { $0.path == url.path }) {
            let type = UTType(filenameExtension: url.pathExtension)?.preferredMIMEType ?? "application/octet-stream"
            attachments.append(ChatAttachment(path: url.path, mediaType: type, filename: url.lastPathComponent))
        }
    }

    public func removeAttachment(_ attachment: ChatAttachment) {
        attachments.removeAll { $0 == attachment }
    }

    /// Adds dictated words to the draft, after a space when it has text already.
    public func appendDictation(_ text: String) {
        draft = draft.isEmpty ? text : "\(draft) \(text)"
    }

    /// Stops the reply; what was written is kept, and the saved reply still arrives (`stopped`).
    public func stopReply() {
        stopRequested = true
        activeReply?.stop()
    }

    private func stream(_ input: ChatInput, turnIds: (question: String, reply: String)) async {
        defer {
            activeReply = nil
            isStreaming = false
            loadingModel = false
            mcpApprovals.removeAll()
            if let index = turns.firstIndex(where: { $0.id == turnIds.reply }) { turns[index].isStreaming = false }
        }
        do {
            let reply = try await client.streamChat(input)
            activeReply = reply
            if stopRequested { reply.stop() }
            if sessionId == nil {
                sessionId = reply.sessionId
                onCreated?(reply.sessionId)
            }
            setMessageId(reply.questionId, of: turnIds.question)
            setMessageId(reply.replyId, of: turnIds.reply)
            for try await event in reply.events {
                switch event {
                case .finished(let message, _):
                    await waitUntilRevealed()
                    settle(message)
                case .stopped(let message):
                    revealAll()
                    settle(message)
                case .failed(let error, let message):
                    revealAll()
                    if let message {
                        settle(message)
                    } else {
                        dropEmptyReply(turnIds.reply)
                        if !error.isCancellation { failure = error }
                    }
                default:
                    pending.append(event)
                    startRevealing()
                }
            }
        } catch let error as ClientError {
            revealAll()
            dropEmptyReply(turnIds.reply)
            if !error.isCancellation { failure = error }
        } catch is CancellationError {
        } catch {
            failure = ClientError(code: .internal, detail: String(describing: error))
        }
    }

    private func setMessageId(_ messageId: String, of turnId: String) {
        guard let index = turns.firstIndex(where: { $0.id == turnId }) else { return }
        turns[index].messageId = messageId
    }

    /// The saved message takes the place of its turn, which keeps its identity on screen.
    private func settle(_ message: ChatMessage) {
        guard let index = turns.firstIndex(where: { $0.messageId == message.id }) else { return }
        turns[index].apply(message)
    }

    /// A reply that never showed anything goes, when it failed before it was saved.
    private func dropEmptyReply(_ turnId: String) {
        guard let index = turns.firstIndex(where: { $0.id == turnId }), turns[index].parts.isEmpty else { return }
        turns.remove(at: index)
    }

    // MARK: Revealing

    private func startRevealing() {
        guard revealing == nil else { return }
        revealing = Task { [weak self] in
            while let self, !self.pending.isEmpty {
                self.revealFrame()
                try? await Task.sleep(for: Self.frame)
            }
            self?.revealing = nil
        }
    }

    private func waitUntilRevealed() async {
        while !pending.isEmpty, !Task.isCancelled { try? await Task.sleep(for: Self.frame) }
    }

    /// Shows a frame's share of the waiting text, and every other event up to where the text stops.
    private func revealFrame() {
        guard let last = turns.indices.last, !turns[last].isUser else {
            pending = []
            return
        }
        let waiting = pending.reduce(0) { count, event in
            switch event {
            case .textDelta(let text), .reasoningDelta(let text): count + text.count
            default: count
            }
        }
        var budget = max(Self.minimumReveal, waiting / Self.revealFrames)
        var reply = turns[last]
        while let event = pending.first {
            switch event {
            case .textDelta(let text), .reasoningDelta(let text):
                guard budget > 0 else { break }
                let isReasoning = if case .reasoningDelta = event { true } else { false }
                let shown = String(text.prefix(budget))
                reply.append(text: shown, reasoning: isReasoning)
                budget -= shown.count
                let rest = String(text.dropFirst(shown.count))
                if rest.isEmpty {
                    pending.removeFirst()
                } else {
                    pending[0] = isReasoning ? .reasoningDelta(rest) : .textDelta(rest)
                }
                continue
            default:
                apply(event, to: &reply)
                pending.removeFirst()
                continue
            }
            break
        }
        loadingModel = false
        turns[last] = reply
    }

    /// Shows everything waiting at once (the reply stopped or failed).
    private func revealAll() {
        guard !pending.isEmpty, let last = turns.indices.last, !turns[last].isUser else {
            pending = []
            return
        }
        var reply = turns[last]
        for event in pending {
            switch event {
            case .textDelta(let text): reply.append(text: text, reasoning: false)
            case .reasoningDelta(let text): reply.append(text: text, reasoning: true)
            default: apply(event, to: &reply)
            }
        }
        pending = []
        turns[last] = reply
    }

    private func apply(_ event: ChatEvent, to reply: inout ChatTurn) {
        switch event {
        case .toolCall(let call): reply.update(call)
        case .sourcesFound(let sources): reply.parts += sources.map(ChatPart.source)
        case .textDelta, .reasoningDelta, .finished, .stopped, .failed: break
        }
    }

    // MARK: Loading

    /// Loads the chat; turns already on screen take on their saved message in place, keeping their identity.
    func load(_ id: String) async {
        // The turns and the end of loading land in one update, so they fade in together.
        defer { isLoading = false }
        do {
            let chat = try await client.getChat(id: id)
            title = chat.title
            var loaded = chat.messages.map { message in
                guard var turn = turns.first(where: { $0.messageId == message.id }) else { return ChatTurn(message) }
                turn.apply(message)
                return turn
            }
            let ids = Array(Set(loaded.filter { $0.mentions.isEmpty }.flatMap(\.mentionIds)))
            if !ids.isEmpty {
                let found = (try? await client.getItems(kind: .meeting, ids: ids)) ?? []
                let meetings = found.compactMap { if case .meeting(let meeting) = $0 { meeting } else { nil } }
                for index in loaded.indices where loaded[index].mentions.isEmpty {
                    loaded[index].mentions = meetings.filter { loaded[index].mentionIds.contains($0.id) }
                }
            }
            turns = loaded
        } catch let error as ClientError {
            if turns.isEmpty { failure = error }
        } catch {}
    }

    // MARK: Models

    public func loadModels() async {
        modelChoices = (try? await client.listModelChoices(.chat)) ?? modelChoices
        selectedModel = (try? await client.getDefaultModels()).map(\.chatModel).flatMap { $0.isEmpty ? nil : $0 }
    }

    /// Picks the chat model (the default for new chats).
    public func choose(model: ModelChoice) async {
        guard !isModelLocked, model.ready else { return }
        selectedModel = model.value
        try? await client.updateDefaultModels(.setChatModel(model.value))
    }

    /// Picks the chat model by its value (a menu's selection).
    public func choose(value: String) async {
        guard let choice = modelChoices.groups.flatMap(\.choices).first(where: { $0.value == value }) else { return }
        await choose(model: choice)
    }

    public var selectedChoice: ModelChoice? {
        modelChoices.groups.flatMap(\.choices).first { $0.value == selectedModel }
    }

    /// The logo and name of the model that wrote `turn`, as the model menu shows them: "Provider · Model", one name
    /// when they match. A reply still streaming is the selected model's.
    public func replyModel(of turn: ChatTurn) -> (logo: String, title: String) {
        let groups = modelChoices.groups
        let choice: ModelChoice? =
            if let provider = turn.provider, let id = turn.model {
                groups.flatMap(\.choices).first { $0.provider == provider && $0.modelId == id }
            } else {
                selectedChoice
            }
        guard let choice else {
            let named = [turn.provider, turn.model].compactMap { $0 }.joined(separator: MenuOption.factSeparator)
            return (turn.provider.map(BrandLogo.provider) ?? BrandLogo.generic, named)
        }
        let providerTitle = groups.first { $0.provider == choice.provider }?.title ?? choice.provider
        let title =
            providerTitle == choice.label ? choice.label : providerTitle + MenuOption.factSeparator + choice.label
        return (BrandLogo.model(logo: choice.logo, maker: choice.maker), title)
    }

    // MARK: Read aloud

    /// Reads `turn` aloud with the Settings voice, or stops it if it is the one being read.
    public func toggleReadAloud(_ turn: ChatTurn) {
        if readingAloud == turn.id {
            stopReadingAloud()
            return
        }
        if readingAloud != nil { client.stopSpeech() }
        speechRequest += 1
        let request = speechRequest
        readingAloud = turn.id
        preparingSpeech = true
        let text = turn.text
        Task { [weak self] in
            do {
                try await self?.client.speakReply(requestId: request, text: text)
            } catch let error as ClientError {
                guard let self, self.speechRequest == request else { return }
                self.endSpeech()
                if !error.isCancellation { self.failure = error }
            } catch {}
        }
    }

    public func stopReadingAloud() {
        client.stopSpeech()
        endSpeech()
    }

    private func endSpeech() {
        readingAloud = nil
        preparingSpeech = false
    }

    // MARK: Approvals

    public func answer(_ approval: ApprovalRequest, approved: Bool, editedText: String? = nil) async {
        approvals.removeAll { $0.approvalId == approval.approvalId }
        do {
            try await client.answerApproval(approvalId: approval.approvalId, approved: approved, editedText: editedText)
        } catch let error as ClientError {
            failure = error
        } catch {}
    }

    public func answer(_ request: McpApprovalRequest, decision: McpDecision) async {
        mcpApprovals.removeAll { $0.callId == request.callId }
        do {
            try await client.answerMcpApproval(callId: request.callId, decision: decision)
        } catch let error as ClientError {
            failure = error
        } catch {}
    }

    private func receive(_ event: AppEvent) {
        switch event {
        case .chatSaved(let id) where id == sessionId && !isStreaming:
            Task { await load(id) }
        case .approvalRequested(let request) where request.sessionId == nil || request.sessionId == sessionId:
            approvals.append(request)
        case .mcpApprovalRequested(let request) where isStreaming:
            mcpApprovals.append(request)
        case .modelLoadStarted where isStreaming:
            loadingModel = true
        case .modelLoadChanged:
            loadingModel = false
        case .speechChunkStarted(let request, _, _) where request == speechRequest:
            preparingSpeech = false
        case .speechFinished(let request) where request == speechRequest:
            endSpeech()
        case .lagged:
            if let sessionId, !isStreaming { Task { await load(sessionId) } }
        default:
            break
        }
    }
}
