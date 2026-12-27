import Foundation
import Synchronization

/// `BackendClient` in memory, for tests, previews and the app's `--mock` mode.
public final class MockClient: BackendClient {
    let store: Mutex<MockState>
    private let subscribers = Mutex<[UUID: AsyncStream<AppEvent>.Continuation]>([:])
    private let levelReaders = Mutex<[UUID: AsyncStream<DictationLevels>.Continuation]>([:])
    /// Where a held `startDictation` waits (`MockState.dictationHoldsStart`).
    private let startGate = MockGate()

    public init(state: MockState = MockState()) {
        store = Mutex(state)
    }

    /// The state as it is now.
    public var state: MockState { store.withLock { $0 } }

    /// Changes the state directly (no events).
    public func update(_ change: (inout MockState) -> Void) {
        store.withLock { change(&$0) }
    }

    /// Emits `event` to every subscriber.
    public func send(_ event: AppEvent) {
        for continuation in subscribers.withLock({ Array($0.values) }) {
            continuation.yield(event)
        }
    }

    /// Records the call and throws when a failure was queued for it.
    func enter(_ name: String = #function) throws {
        let method = String(name.prefix { $0 != "(" })
        let failure = store.withLock { state -> ClientError? in
            state.calls.append(method)
            return state.failures.removeValue(forKey: method)
        }
        if let failure { throw failure }
    }

    /// Waits as long as `delays` says this method takes.
    private func wait(_ name: String = #function) async {
        let method = String(name.prefix { $0 != "(" })
        if let delay = store.withLock({ $0.delays[method] }) { try? await Task.sleep(for: delay) }
    }

    private func log(_ name: String = #function) {
        let method = String(name.prefix { $0 != "(" })
        store.withLock { $0.calls.append(method) }
    }

    func notFound(_ what: String) -> ClientError { ClientError(code: .notFound, detail: "\(what) not found") }

    /// The demo's reply, in the uneven chunks a model streams.
    static let demoReply: [String] = {
        let answer = """
            Here's where the launch stands, pulled from this week's standup and the design review.

            **What's done.** The beta build passed review on Tuesday, and the onboarding flow now matches the new \
            designs. Sam closed the last two crash reports, so the build is stable enough to share.

            **What's left before Friday:**

            1. Finish the help docs for the new composer and the model picker.
            2. Record the walkthrough video, which Priya offered to narrate.
            3. Send the beta invite to the first two hundred people on the waitlist.

            **Risks.** The docs are the tightest item: they depend on final screenshots, which can't be taken until \
            the copy changes land on Wednesday. If those slip, the invite can still go out with a short note that the \
            docs are coming the following Monday.

            The invite can go out from the release script once the docs land:

            ```swift
            // Sends the beta invite to the first wave of the waitlist.
            func sendInvites(to waitlist: [Person], wave: Int = 200) async throws -> Int {
                let firstWave = waitlist.prefix(wave)
                for person in firstWave where person.consented {
                    try await mailer.send(.betaInvite, to: person.email)
                }
                return firstWave.count
            }
            ```

            Want me to draft the beta invite, or turn the open items into to-dos with owners and dates?
            """
        var chunks: [String] = []
        var rest = Substring(answer)
        var size = 3
        while !rest.isEmpty {
            chunks.append(String(rest.prefix(size)))
            rest = rest.dropFirst(size)
            size = size % 37 + 7
        }
        return chunks
    }()
    static let demoChunkGap: Duration = .milliseconds(100)
    /// The demo reply's follow-ups.
    static let demoSuggestions = [
        "Draft the beta invite", "Turn the open items into to-dos", "What happens if the docs slip?",
    ]

    /// A question as the backend saves it: its text, files and mentions.
    static func question(_ input: ChatInput, id: String, at date: Date) -> ChatMessage {
        var parts: [ChatPart] = [.text(input.text)]
        parts += input.attachments.map {
            .file(AttachedFile(path: "assets/" + $0.filename, filename: $0.filename, mediaType: $0.mediaType))
        }
        if !input.references.isEmpty { parts.append(.references(input.references.map { ShownReference($0) })) }
        return ChatMessage(id: id, role: "user", text: input.text, parts: parts, createdAt: date)
    }

    /// A reply as the backend saves it, from the events it streamed.
    static func reply(of script: [ChatEvent], id: String, on model: ModelRef, at date: Date) -> ChatMessage {
        var parts: [ChatPart] = []
        for event in script { parts.apply(event) }
        let text = parts.compactMap { if case .text(let text) = $0 { text } else { nil } }.joined()
        // As the backend reads a reply's sources from its parts: each page searched.
        let sources = parts.compactMap { part -> ReplySource? in
            if case .source(let page) = part { .web(url: page.url, title: page.title) } else { nil }
        }
        return ChatMessage(
            id: id, role: "model", text: text, parts: parts, provider: model.provider, model: model.model,
            createdAt: date, sources: sources)
    }

    // MARK: Lifecycle

    public func capabilities() -> Capabilities { store.withLock { $0.capabilities } }

    public func events() -> AsyncStream<AppEvent> {
        let id = UUID()
        let (stream, continuation) = AsyncStream<AppEvent>.makeStream()
        subscribers.withLock { $0[id] = continuation }
        continuation.onTermination = { [weak self] _ in
            _ = self?.subscribers.withLock { $0.removeValue(forKey: id) }
        }
        return stream
    }

    public func shutdown() async -> Bool {
        log()
        for continuation in subscribers.withLock({ Array($0.values) }) { continuation.finish() }
        return true
    }

    // MARK: Chat

    /// The chat cut back before its last question, then that question asked again, as the backend answers it in place.
    public func retryReply(sessionId: String, reasoningEffort: ReasoningEffort) async throws -> ChatReply {
        let question = store.withLock { state -> ChatMessage? in
            guard var messages = state.chatMessages[sessionId],
                let asked = messages.lastIndex(where: { $0.role == "user" })
            else { return nil }
            let question = messages[asked]
            messages.removeSubrange(asked...)
            state.chatMessages[sessionId] = messages
            return question
        }
        guard let question else { throw ClientError(code: .invalidInput, detail: "no question to answer again") }
        return try await streamChat(
            ChatInput(
                sessionId: sessionId, text: question.text, reasoningEffort: reasoningEffort))
    }

    public func joinReply(sessionId: String) async throws -> ChatReply? { nil }

    public func streamChat(_ input: ChatInput) async throws -> ChatReply {
        try enter()
        let sessionId = input.sessionId ?? UUID().uuidString
        let (script, likeAModel, suggestions) = store.withLock { state -> ([ChatEvent], Bool, [String]) in
            defer { state.chatScript = nil }
            if let script = state.chatScript { return (script, false, state.replySuggestions) }
            if state.streamsLikeAModel {
                return (Self.demoReply.map(ChatEvent.textDelta), true, state.replySuggestions)
            }
            return ([.textDelta("You said: "), .textDelta(input.text)], false, state.replySuggestions)
        }
        let now = Date()
        // The chat's own model, else the chat model setting's choice, as the backend runs a reply on it.
        let runsOn =
            store.withLock { state in
                let choices = state.modelChoices[.chat]?.groups.flatMap(\.choices)
                return state.chats[sessionId]?.model
                    ?? choices?.first { $0.value == state.defaultModels.chatModel }?.ref
            } ?? ModelRef(provider: "mock", model: "mock")
        let question = Self.question(input, id: UUID().uuidString, at: now)
        // A script may end the reply itself (stopped, failed); its message stands for the saved reply.
        let ending = script.last.flatMap { event -> ChatMessage? in
            switch event {
            case .stopped(let message): message
            case .failed(_, let message): message
            default: nil
            }
        }
        var finished = Self.reply(of: script, id: UUID().uuidString, on: runsOn, at: now)
        finished.suggestions = suggestions
        let reply = ending ?? finished
        store.withLock { state in
            var chat =
                state.chats[sessionId]
                ?? Chat(
                    id: sessionId, title: String(input.text.prefix(40)), meetingId: input.meetingId, lastMessageAt: now)
            state.chatMessages[sessionId, default: []] += [question, reply]
            chat.lastMessageAt = now
            state.chats[sessionId] = chat
        }
        // Stop ends the reply where it got to, saved, as the backend does.
        let stopped = StopSignal()
        let events = AsyncThrowingStream<ChatEvent, any Error> { continuation in
            let task = Task {
                var shown: [ChatEvent] = []
                for event in script {
                    if likeAModel { try? await Task.sleep(for: Self.demoChunkGap) }
                    if stopped.isOn {
                        let partial = Self.reply(of: shown, id: reply.id, on: runsOn, at: now)
                        self.saveReply(partial, in: sessionId)
                        continuation.yield(.stopped(partial))
                        continuation.finish()
                        return
                    }
                    continuation.yield(event)
                    shown.append(event)
                }
                if ending == nil { continuation.yield(.finished(reply)) }
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
        send(.chatSaved(sessionId: sessionId))
        return ChatReply(
            sessionId: sessionId, questionId: question.id, replyId: reply.id, events: events,
            stop: { stopped.turnOn() })
    }

    /// Saves a reply in place of the one with its id.
    private func saveReply(_ reply: ChatMessage, in sessionId: String) {
        store.withLock { state in
            guard let index = state.chatMessages[sessionId]?.firstIndex(where: { $0.id == reply.id }) else { return }
            state.chatMessages[sessionId]?[index] = reply
        }
    }

    public func answerProposal(
        messageId: String, callId: String, approved: Bool, edits: ProposalEdits
    ) async throws -> Proposal {
        try enter()
        var proposal = try findProposal(messageId: messageId, callId: callId)
        proposal.decision = approved ? .committed : .declined
        guard approved else { return proposal }
        if let text = edits.text { proposal.text = text }
        // A proposal is of settings or of people; the places are in the one it holds.
        for place in edits.leftOut where proposal.settings.indices.contains(place) {
            proposal.settings[place].leftOut = true
        }
        for place in edits.leftOut where proposal.entities.indices.contains(place) {
            proposal.entities[place].leftOut = true
        }
        return proposal
    }

    public func undoProposal(messageId: String, callId: String) async throws -> Proposal {
        try enter()
        var proposal = try findProposal(messageId: messageId, callId: callId)
        proposal.decision = .undone
        return proposal
    }

    func findProposal(messageId: String, callId: String) throws -> Proposal {
        let parts = store.withLock { $0.chatMessages.values.joined().first { $0.id == messageId }?.parts ?? [] }
        let proposed = parts.lazy.compactMap { part -> Proposal? in
            if case .tool(let call) = part, call.id == callId { call.output?.meta?.proposal } else { nil }
        }.first
        guard let proposed else { throw ClientError(code: .internal, detail: "nothing was proposed") }
        return proposed
    }

    // MARK: Sessions

    public func listItems(before: ItemCursor?, limit: Int, filter: ItemFilter) async throws -> [SessionItem] {
        try enter()
        let all = store.withLock { state -> [SessionItem] in
            let meetings = state.meetings.values.map { SessionItem.meeting($0.row) }
            let chats = state.listedChats.map { SessionItem.chat(Self.summary($0, in: state)) }
            return meetings + chats
        }
        return
            all
            .filter { item in
                switch (filter.kind, item) {
                case (nil, _), (.meeting, .meeting), (.chat, .chat): true
                default: false
                }
            }
            .sorted { ($0.at, $0.id) > ($1.at, $1.id) }
            .filter { item in before.map { (item.at, item.cursor.id) < ($0.at, $0.id) } ?? true }
            .prefix(limit)
            .map { $0 }
    }

    public func getItems(kind: ItemKind, ids: [String]) async throws -> [SessionItem] {
        try enter()
        return store.withLock { state in
            ids.compactMap { id in
                switch kind {
                case .meeting: state.meetings[id].map { .meeting($0.row) }
                case .chat: state.chats[id].map { .chat(Self.summary($0, in: state)) }
                case .file, .dictation: nil
                }
            }
        }
    }

    public func countItems() async throws -> ItemCounts {
        try enter()
        return store.withLock { ItemCounts(meetings: $0.meetings.count, chats: $0.listedChats.count) }
    }

    public func search(query: String, kinds: [SearchKind], cursor: String?, limit: Int) async throws -> SearchPage {
        try enter()
        let sources = store.withLock { state in
            state.meetings.values.map {
                MockSearch.Source(
                    kind: .meeting, id: $0.id, title: $0.title, text: $0.turns.map(\.text).joined(separator: " "),
                    at: $0.createdAt)
            }
                + state.chats.values.map {
                    MockSearch.Source(
                        kind: .chat, id: $0.id, title: $0.title,
                        text: (state.chatMessages[$0.id] ?? []).map(\.text).joined(separator: " "),
                        at: $0.lastMessageAt)
                }
                + state.dictations.values.map {
                    MockSearch.Source(kind: .dictation, id: $0.id, title: "", text: $0.text, at: $0.createdAt)
                }
                + state.assets.values.filter { $0.kind == "file" }.map {
                    MockSearch.Source(
                        kind: .file, id: $0.id, title: Self.knowledgeFile($0).name, text: "", at: $0.createdAt)
                }
        }
        return MockSearch.search(sources, query: query, kinds: kinds, cursor: cursor, limit: limit)
    }

    public func findReferences(words: String, group: ReferenceGroup?, chatId: String?, skip: Int) async throws
        -> ReferencePage
    {
        try enter()
        let rows = store.withLock { Self.referenceRows($0, chatId: chatId) }
        return MockReferences.find(rows, words: words, group: group)
    }

    /// `message` with what its references point to now, as the backend reads one.
    private static func markReferences(of message: ChatMessage, in state: MockState) -> ChatMessage {
        let rows = referenceRows(state, chatId: nil).values.flatMap(\.self)
        var message = message
        message.parts = message.parts.map { part in
            guard case .references(let references) = part else { return part }
            return .references(
                references.map { shown in
                    let reference = shown.sent.reference
                    let row = rows.first { $0.reference.kind == reference.kind && $0.reference.id == reference.id }
                    let sort = reference.kind == .skill ? "" : row?.detail
                    return ShownReference(shown.sent, sort: sort ?? "", isDeleted: row == nil)
                })
        }
        return message
    }

    /// Everything "@" offers, by group, newest first.
    private static func referenceRows(_ state: MockState, chatId: String?) -> [ReferenceGroup: [ReferenceRow]] {
        let tools: [(String, String, ChatToolsMenu.BuiltIn, unavailable: ReferenceState)] = [
            ("web_search", "Web Search", state.chatTools.webSearch, .modelHasNoWebSearch),
            ("roci_todo", "To-dos", state.chatTools.todos, .modelTakesNoTools),
            ("apple_calendar", "Calendar", state.chatTools.appleCalendar, .modelTakesNoTools),
            ("roci_image", "Images", state.chatTools.imageGeneration, .needsImageModel),
        ]
        let builtIn = tools.map { key, title, tool, unavailable in
            ReferenceRow(
                Reference(kind: .tool, id: key, label: title),
                state: tool.available ? (tool.on ? .ready : .offInTools) : unavailable)
        }
        let apps = state.chatTools.servers.map {
            ReferenceRow(
                Reference(kind: .app, id: $0.name, label: $0.name),
                state: $0.status == .connected ? .ready : .notConnected)
        }
        return [
            .skills: state.skills.filter(\.enabled).map {
                ReferenceRow(Reference(kind: .skill, id: $0.id, label: $0.name), detail: $0.description)
            },
            .tools: builtIn + apps,
            .meetings: state.meetings.values.sorted { $0.createdAt > $1.createdAt }.map {
                ReferenceRow(Reference(kind: .meeting, id: $0.id, label: $0.title), at: $0.createdAt)
            },
            .people: state.entities.values.map(\.entity).sorted { $0.name < $1.name }.map {
                ReferenceRow(Reference(kind: .entity, id: $0.id, label: $0.name), detail: $0.entityType)
            },
            .files: state.assets.values.filter { $0.kind == "file" }.sorted { $0.createdAt > $1.createdAt }.map {
                let file = knowledgeFile($0)
                return ReferenceRow(
                    Reference(kind: .file, id: $0.path, label: file.name), detail: file.mediaType, at: $0.createdAt)
            },
            .chats: state.listedChats.filter { $0.id != chatId }.sorted { $0.lastMessageAt > $1.lastMessageAt }.map {
                ReferenceRow(Reference(kind: .chat, id: $0.id, label: $0.title), at: $0.lastMessageAt)
            },
        ]
    }

    public func getChat(id: String) async throws -> Chat {
        try enter()
        guard var chat = store.withLock({ $0.chats[id] }) else { throw notFound("chat") }
        // The backend's rule: the model picked for it, else that of the first reply that didn't fail.
        chat.model =
            chat.model
            ?? (store.withLock { $0.chatMessages[id] } ?? []).lazy.filter { $0.error == nil }
            .compactMap(\.writer).first
        return chat
    }

    public func setChatModel(id: String, model: String) async throws {
        let now = try await getChat(id: id).model
        try store.withLock { state in
            let choice = state.modelChoices[.chat]?.groups.flatMap(\.choices).first { $0.value == model }
            // The backend's rule: a chat stays with its provider.
            guard let choice, choice.provider == now?.provider else {
                throw ClientError(code: .invalidInput, detail: "a chat stays with its provider")
            }
            state.chats[id]?.model = choice.ref
        }
    }

    /// The backend's paging: up to `limit` messages before `beforeSeq` (the latest when nil), oldest first.
    public func getChatMessages(id: String, beforeSeq: Int64?, limit: Int) async throws -> ChatMessagePage {
        try enter()
        let messages = store.withLock { $0.chatMessages[id] } ?? []
        let end = beforeSeq.map { min(max(Int($0), 0), messages.count) } ?? messages.count
        let start = max(end - limit, 0)
        let shown = store.withLock { state in messages[start..<end].map { Self.markReferences(of: $0, in: state) } }
        return ChatMessagePage(
            messages: shown, oldestSeq: start < end ? Int64(start) : nil, hasOlder: start > 0)
    }

    /// The list row of `chat`, with its message count.
    private static func summary(_ chat: Chat, in state: MockState) -> ChatSummary {
        chat.summary(messageCount: state.chatMessages[chat.id]?.count ?? 0)
    }

    public func findPassage(chatId: String, key: String) async throws -> ReplySource? {
        try enter()
        let sources = store.withLock { $0.chatMessages[chatId] ?? [] }.flatMap(\.sources)
        return sources.first { if case .document = $0 { true } else { false } }
    }

    public func saveChat(_ input: ChatSaveInput) async throws {
        try enter()
        store.withLock { state in
            state.chats[input.id] = Chat(
                id: input.id, title: input.title, meetingId: input.meetingId, lastMessageAt: input.lastMessageAt)
            state.chatMessages[input.id] = input.messages.map { message in
                ChatMessage(
                    id: message.id, role: message.role, text: message.text, provider: message.provider,
                    model: message.model, createdAt: message.createdAt)
            }
        }
        send(.chatSaved(sessionId: input.id))
    }

    public func renameChat(id: String, title: String) async throws {
        try enter()
        try store.withLock { state in
            guard state.chats[id] != nil else { throw notFound("chat") }
            state.chats[id]?.title = title
        }
        send(.chatSaved(sessionId: id))
    }

    public func deleteChat(id: String) async throws {
        try enter()
        store.withLock { state in
            state.chats[id] = nil
            state.chatMessages[id] = nil
        }
        send(.chatDeleted(sessionId: id))
    }

    // MARK: Meetings

    /// The turns a meeting's detail carries, as the backend's (`FIRST_TURNS`).
    static let firstTurns = 100

    /// The meeting as held, every turn in it.
    private func storedMeeting(id: String) throws -> MeetingDetail {
        guard let meeting = store.withLock({ $0.meetings[id] }) else { throw notFound("meeting") }
        return meeting
    }

    public func getMeeting(id: String) async throws -> MeetingDetail {
        try enter()
        var meeting = try storedMeeting(id: id)
        meeting.turnCount = meeting.turns.count
        meeting.turns = Array(meeting.turns.prefix(Self.firstTurns))
        return meeting
    }

    public func getMeetingTurns(id: String, from: Int, limit: Int) async throws -> MeetingTurns {
        try enter()
        let turns = try storedMeeting(id: id).turns
        return MeetingTurns(turns: Array(turns.dropFirst(from).prefix(limit)), total: turns.count)
    }

    public func listExistingMeetings(ids: [String]) async throws -> [String] {
        try enter()
        return store.withLock { state in ids.filter { state.meetings[$0] != nil } }
    }

    public func importMeeting(_ input: ImportInput) async throws -> String {
        try enter()
        let id = UUID().uuidString
        let now = Date()
        store.withLock { state in
            state.meetings[id] = MeetingDetail(
                id: id, title: input.title, inputSource: input.audioPath == nil ? "transcript-import" : "audio-import",
                phase: input.audioPath == nil ? .transcribed : .captured,
                createdAt: input.createdAt ?? now, updatedAt: now, categories: [],
                turns: input.transcript.map { [Turn(speaker: nil, startMs: 0, text: $0)] } ?? [],
                recordings: input.audioPath == nil
                    ? [] : [Recording(id: UUID().uuidString, filename: "\(id).wav", createdAt: now)])
        }
        send(.meetingUpdated(meetingId: id))
        return id
    }

    public func renameMeeting(id: String, title: String) async throws {
        try enter()
        try store.withLock { state in
            guard state.meetings[id] != nil else { throw notFound("meeting") }
            state.meetings[id]?.title = title
        }
        send(.meetingUpdated(meetingId: id))
    }

    public func deleteMeeting(id: String) async throws {
        try enter()
        store.withLock { state in
            state.meetings.removeValue(forKey: id)
            state.todos = state.todos.filter { $0.value.meetingId != id }
        }
        send(.meetingDeleted(meetingId: id))
    }

    public func listCategories() async throws -> [Category] {
        try enter()
        let names = store.withLock { Set($0.meetings.values.flatMap(\.categories)) }
        return names.sorted().map { Category(id: $0, name: $0, createdAt: .distantPast) }
    }

    public func saveMeetingNotes(meetingId: String, text: String) async throws {
        try enter()
        try store.withLock { state in
            guard state.meetings[meetingId] != nil else { throw notFound("meeting") }
            state.meetings[meetingId]?.notes = MeetingNotes(text: text, updatedAt: Date())
        }
        send(.meetingUpdated(meetingId: meetingId))
    }

    public func listTodos(
        query: String, show: TodoShow, meetingId: String?, limit: Int, offset: Int
    ) async throws -> TodoPage {
        try enter()
        let words = query.lowercased().split(separator: " ").map(String.init)
        let matched = store.withLock { Array($0.todos.values) }
            .filter { meetingId == nil || $0.meetingId == meetingId }
            .filter { todo in
                let fields = [todo.text, todo.meetingTitle ?? "", todo.owner ?? ""].map { $0.lowercased() }
                return words.allSatisfy { word in fields.contains { $0.contains(word) } }
            }
        let shown = matched.filter { todo in
            switch show {
            case .all: true
            case .open: !todo.completed
            case .today: todo.section == .today
            case .overdue: todo.section == .overdue
            case .completed: todo.completed
            }
        }
        .sorted {
            let rank = { (todo: TodoItem) in TodoSection.allCases.firstIndex(of: todo.section) ?? 0 }
            return (rank($0), $1.createdAt) < (rank($1), $0.createdAt)
        }
        let start = min(offset, shown.count)
        let done = matched.filter(\.completed).count
        return TodoPage(
            items: Array(shown[start..<min(start + limit, shown.count)]), total: shown.count,
            open: matched.count - done, done: done)
    }

    public func listMeetingTodos(meetingId: String) async throws -> [TodoItem] {
        try enter()
        return store.withLock {
            $0.todos.values.filter { $0.meetingId == meetingId }.sorted { $0.createdAt < $1.createdAt }
        }
    }

    public func saveTodo(_ input: TodoInput) async throws {
        try enter()
        let meetingId = store.withLock { state -> String? in
            let existing = state.todos[input.id]
            let meeting = input.meetingId.flatMap { state.meetings[$0] }
            state.todos[input.id] = TodoItem(
                id: input.id, meetingId: input.meetingId, meetingTitle: meeting?.title,
                meetingCreatedAt: meeting?.createdAt, text: input.text, owner: input.owner, due: input.due,
                section: (input.completed ?? existing?.completed ?? false)
                    ? .completed : (input.due == nil ? .noDate : .upcoming),
                completed: input.completed ?? existing?.completed ?? false,
                source: input.source ?? existing?.source ?? "user",
                createdAt: existing?.createdAt ?? input.createdAt ?? Date(), reminder: existing?.reminder)
            return input.meetingId
        }
        if let meetingId { send(.meetingUpdated(meetingId: meetingId)) }
        send(.todosChanged(todoIds: [input.id]))
    }

    public func setTodoCompleted(id: String, completed: Bool) async throws {
        try enter()
        try store.withLock { state in
            guard state.todos[id] != nil else { throw notFound("to-do") }
            state.todos[id]?.completed = completed
            let due = state.todos[id]?.due
            state.todos[id]?.section = completed ? .completed : (due == nil ? .noDate : .upcoming)
            if completed { state.todos[id]?.reminder = nil }
        }
        send(.todosChanged(todoIds: [id]))
    }

    public func deleteTodo(id: String) async throws {
        try enter()
        _ = store.withLock { $0.todos.removeValue(forKey: id) }
        send(.todosChanged(todoIds: [id]))
    }

    public func scheduleTodoReminder(todoId: String, fireAt: Date) async throws {
        try enter()
        store.withLock { state in
            state.todos[todoId]?.reminder = Reminder(
                notificationId: 0, fireAt: fireAt, status: "scheduled", createdAt: Date())
        }
        send(.todosChanged(todoIds: [todoId]))
    }

    public func removeTodoReminder(todoId: String) async throws {
        try enter()
        store.withLock { $0.todos[todoId]?.reminder = nil }
        send(.todosChanged(todoIds: [todoId]))
    }

    public func runMeeting(id: String) async throws -> StepOutcome {
        try enter()
        send(.meetingUpdated(meetingId: id))
        return .done
    }

    public func redoMeeting(
        id: String, from first: MeetingStep, names: [String], choices: RunChoices
    ) async throws -> StepOutcome {
        try enter()
        send(.meetingUpdated(meetingId: id))
        return store.withLock { state in
            state.redone.append((first, names, choices))
            state.meetings[id]?.names = names
            return state.redoOutcome
        }
    }

    public func restoreMeetingVersion(id: String) async throws {
        try enter()
        send(.meetingUpdated(meetingId: id))
    }

    /// The demo's turns stand for all a meeting says.
    public func countName(meetingId: String, heard: String, name: String) async throws -> Int {
        try enter()
        guard !heard.isEmpty else { return 0 }
        return store.withLock { state in
            (state.meetings[meetingId]?.turns ?? []).reduce(0) { $0 + $1.text.components(separatedBy: heard).count - 1 }
        }
    }

    public func correctName(
        meetingId: String, heard: String, name: String, remember: Bool
    ) async throws -> PersonalizationProblem? {
        try enter()
        if remember, let problem = store.withLock({ $0.personalizationProblem }) { return problem }
        store.withLock { state in
            for index in (state.meetings[meetingId]?.turns ?? []).indices {
                state.meetings[meetingId]?.turns[index].text.replace(heard, with: name)
            }
        }
        send(.meetingUpdated(meetingId: meetingId))
        return nil
    }

    public func cancelMeeting(id: String) { log() }

    // MARK: Recording

    public func startRecording(_ input: RecordInput) async throws -> RecordingStart {
        try enter()
        // A dictation lets the microphone go once it's transcribing.
        if store.withLock({ $0.dictationId != nil && $0.dictationState != .transcribing }) {
            throw ClientError(code: .micBusyDictation, detail: "a dictation has the microphone")
        }
        if let (kind, state) = store.withLock({ $0.missingPermission(PermissionKind.allCases) }) {
            return .missingPermission(kind: kind, state: state)
        }
        let id = UUID().uuidString
        let now = Date()
        store.withLock { state in
            state.meetings[id] = MeetingDetail(
                id: id, title: input.title, inputSource: input.source?.rawValue ?? "",
                phase: .recording,
                calendarEventId: input.calendarEvent?.eventId,
                participants: input.calendarEvent?.attendees.compactMap { $0.name ?? $0.email } ?? [], createdAt: now,
                updatedAt: now,
                categories: [])
            state.recorder = .recording(meetingId: id, recorded: .zero, paused: false, liveStreaming: true)
            state.liveDraft = LiveDraft(meetingId: id, live: true)
        }
        send(.recordingStarted(meetingId: id))
        return .started(meetingId: id)
    }

    public func stopRecording(saveForLater: Bool) async throws -> String? {
        try enter()
        let id = store.withLock { state -> String? in
            guard let id = state.recorder.meetingId else { return nil }
            state.recorder = .idle
            state.meetings[id]?.phase = saveForLater ? .captured : .ready
            state.meetings[id]?.recordings = [
                Recording(id: UUID().uuidString, filename: "\(id).wav", durationSeconds: 1, createdAt: Date())
            ]
            return id
        }
        if let id {
            send(.recordingStopped(meetingId: id))
            send(.meetingUpdated(meetingId: id))
        }
        return id
    }

    public func pauseRecording() async {
        log()
        setPaused(true)
    }

    public func resumeRecording() async throws {
        try enter()
        setPaused(false)
    }

    private func setPaused(_ paused: Bool) {
        let id = store.withLock { state -> String? in
            guard case .recording(let id, let recorded, _, let live) = state.recorder else { return nil }
            state.recorder = .recording(meetingId: id, recorded: recorded, paused: paused, liveStreaming: live)
            return id
        }
        if let id { send(.recordingPauseChanged(meetingId: id, paused: paused)) }
    }

    public func getRecorderState() async throws -> RecorderState {
        try enter()
        return store.withLock { $0.recorder }
    }

    public func getLiveDraft() async -> LiveDraft { store.withLock { $0.liveDraft } }

    /// The mock records with no dropped source and no question.
    public func getRecordingNotices(meetingId: String) async -> RecordingNotices { RecordingNotices() }

    public func answerRecordingCheck(keep: Bool) {}

    public func recoverMeetings() async throws -> [String] {
        try enter()
        return []
    }

    public func getPermissionState(_ kind: PermissionKind) async -> PermissionState {
        store.withLock { $0.permissions[kind] ?? .needsRequest }
    }

    /// The mock grants what is asked, as a person tapping Allow would.
    public func requestPermission(_ kind: PermissionKind) async -> PermissionState {
        store.withLock { state in
            if state.permissions[kind] != .needsSettings { state.permissions[kind] = .ready }
            return state.permissions[kind] ?? .ready
        }
    }

    // MARK: Transcription

    /// A scripted voice conversation: two questions and their replies word by word, then it listens until it is ended.
    public func startConversation(_ input: ConversationInput) async throws -> ConversationStart {
        try enter()
        let id = UUID().uuidString
        let chat = input.sessionId ?? UUID().uuidString
        let (events, told) = AsyncStream<ConversationEvent>.makeStream()
        let talking = Task {
            await self.talk(in: chat, conversation: id) { told.yield($0) }
        }
        return .started(
            VoiceConversation(
                id: id, events: events, levels: dictationLevels(), setMuted: { _ in },
                end: {
                    talking.cancel()
                    told.yield(.ended(nil))
                    told.finish()
                }))
    }

    public func endConversation() async { log() }

    private static let demoConversation = [
        ("What did we decide about the launch?", "It moved to Friday. Maya asked for one more day of testing."),
        (
            "What is left to test before then, who has it, and is there anything in the import of old notes that could still move the launch?",
            "Two things: the import of old notes, and the invite email. Sam has both, and expects to finish on Wednesday."
        ),
    ]

    private func talk(in chat: String, conversation: String, tell: @Sendable (ConversationEvent) -> Void) async {
        for (asked, answer) in Self.demoConversation {
            guard await talk(asked, answer, in: chat, conversation: conversation, tell: tell) else { return }
        }
    }

    /// One question and its reply, in the backend's order; false once the conversation has ended.
    private func talk(
        _ asked: String, _ answer: String, in chat: String, conversation: String,
        tell: @Sendable (ConversationEvent) -> Void
    ) async -> Bool {
        let ids = (question: UUID().uuidString, reply: UUID().uuidString)
        /// Says `text` a word at a time; false once the conversation has ended.
        func say(_ text: String, _ show: (String) -> ConversationEvent) async -> Bool {
            var said = ""
            for word in text.split(separator: " ") {
                said += (said.isEmpty ? "" : " ") + word
                tell(show(said))
                sendLevels(DictationLevels(id: conversation, low: -18, middle: -24, high: -32))
                guard (try? await Task.sleep(for: Self.demoWordGap)) != nil else { return false }
            }
            return true
        }
        tell(.stateChanged(.listening))
        guard await say(asked, ConversationEvent.wordsHeard) else { return false }
        tell(.stateChanged(.thinking))
        // The question is saved first; its words stay until it is in the chat.
        guard (try? await Task.sleep(for: Self.demoWordGap)) != nil else { return false }
        let now = Date()
        store.withLock { state in
            state.chats[chat] = state.chats[chat] ?? Chat(id: chat, title: asked, lastMessageAt: now)
            state.chatMessages[chat, default: []].append(
                ChatMessage(id: ids.question, role: "user", text: asked, voice: conversation, createdAt: now))
        }
        tell(.asked(sessionId: chat, questionId: ids.question, replyId: ids.reply, text: asked))
        tell(.wordsHeard(""))
        guard (try? await Task.sleep(for: Self.demoThinking)) != nil else { return false }
        store.withLock {
            $0.chatMessages[chat, default: []].append(
                ChatMessage(id: ids.reply, role: "model", text: answer, voice: conversation, createdAt: now))
        }
        // A cough while Roci thinks: it listens for a moment, and the reply goes on.
        tell(.stateChanged(.listening))
        tell(.stateChanged(.thinking))
        tell(.voiceAwaited(replyId: ids.reply))
        guard (try? await Task.sleep(for: Self.demoWordGap)) != nil else { return false }
        tell(.stateChanged(.speaking))
        guard await say(answer, { .replyHeard(replyId: ids.reply, text: $0) }) else { return false }
        tell(.replyEnded(replyId: ids.reply))
        tell(.stateChanged(.listening))
        return true
    }

    private static let demoWordGap = Duration.milliseconds(300)
    private static let demoThinking = Duration.seconds(3)

    /// A scripted dictation, in the real backend's order.
    public func startDictation() async throws -> DictationStart {
        try enter()
        // The permission is checked before anything is claimed, as the backend does.
        if let (kind, state) = store.withLock({ $0.missingPermission([.microphone]) }) {
            return .missingPermission(kind: kind, state: state)
        }
        let started = store.withLock { state -> Result<(id: String, holds: Bool), ClientError> in
            if state.recorder.meetingId != nil {
                return .failure(ClientError(code: .micBusyMeeting, detail: "a recording has the microphone"))
            }
            if state.dictationId != nil {
                return .failure(ClientError(code: .micBusyDictation, detail: "a dictation has the microphone"))
            }
            let id = UUID().uuidString
            state.dictationId = id
            state.dictationState = .starting
            state.dictationChangedAt = Date()
            return .success((id, state.dictationHoldsStart))
        }
        let (id, holds) = try started.get()
        send(.dictationStateChanged(id: id, state: .starting, changedAt: Date()))
        if holds { await startGate.wait() }
        let script = store.withLock { state -> (bands: [[Float]], text: String, losesLive: Bool)? in
            guard state.dictationId == id, !state.dictationStaysStarting else { return nil }
            state.dictationState = .recording
            state.dictationChangedAt = Date()
            return (state.dictationBands, state.dictationText, state.dictationLosesLive)
        }
        guard let script else { return .started(id: id) }
        send(.dictationStateChanged(id: id, state: .recording, changedAt: Date()))
        for frame in script.bands where frame.count == 3 {
            sendLevels(DictationLevels(id: id, low: frame[0], middle: frame[1], high: frame[2]))
        }
        if script.losesLive {
            send(.dictationLiveLost(id: id))
        } else if !script.text.isEmpty {
            send(.dictationTextChanged(id: id, committed: script.text, tentative: ""))
        }
        return .started(id: id)
    }

    /// Lets a held `startDictation` answer (`dictationHoldsStart`); a release before it waits lets it through.
    public func releaseStart() {
        startGate.open()
    }

    /// Sends `levels` to every `dictationLevels()` reader.
    public func sendLevels(_ levels: DictationLevels) {
        for continuation in levelReaders.withLock({ Array($0.values) }) {
            continuation.yield(levels)
        }
    }

    public func stopDictation(id: String, intent: DictationIntent) {
        log()
        enum Stop { case cancelled, transcribing(ends: DictationEnding?, failure: DictationFailure?, text: String) }
        let stopped = store.withLock { state -> Stop? in
            guard state.dictationId == id, state.dictationState != .transcribing else { return nil }
            // Stopped before the microphone delivered: it's cancelled.
            if state.dictationState == .starting {
                state.dictationId = nil
                return .cancelled
            }
            state.dictationState = .transcribing
            state.dictationChangedAt = Date()
            if state.dictationWaitsInTranscribing { return .transcribing(ends: nil, failure: nil, text: "") }
            state.dictationId = nil
            if let failure = state.dictationFails { return .transcribing(ends: .failed, failure: failure, text: "") }
            let text = state.dictationText
            if text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                return .transcribing(ends: .empty, failure: nil, text: "")
            }
            state.dictations[id] = Dictation(id: id, text: text, createdAt: Date())
            return .transcribing(ends: intent == .box ? .box : .send, failure: nil, text: text)
        }
        switch stopped {
        case nil: return
        case .cancelled: send(.dictationEnded(id: id, ending: .cancelled, failure: nil, text: ""))
        case .transcribing(let ending, let failure, let text):
            send(.dictationStateChanged(id: id, state: .transcribing, changedAt: Date()))
            if let ending { send(.dictationEnded(id: id, ending: ending, failure: failure, text: text)) }
        }
    }

    public func cancelDictation(id: String) {
        log()
        let cancelled = store.withLock { state -> Bool in
            guard state.dictationId == id else { return false }
            state.dictationId = nil
            return true
        }
        if cancelled { send(.dictationEnded(id: id, ending: .cancelled, failure: nil, text: "")) }
    }

    public func getDictationState() async -> DictationSnapshot? {
        store.withLock { state in
            state.dictationId.map {
                DictationSnapshot(id: $0, state: state.dictationState, changedAt: state.dictationChangedAt)
            }
        }
    }

    public func dictationLevels() -> AsyncStream<DictationLevels> {
        let id = UUID()
        let (stream, continuation) = AsyncStream<DictationLevels>.makeStream(bufferingPolicy: .bufferingNewest(1))
        levelReaders.withLock { $0[id] = continuation }
        continuation.onTermination = { [weak self] _ in
            _ = self?.levelReaders.withLock { $0.removeValue(forKey: id) }
        }
        return stream
    }

    public func noteDictationUnpasted(id: String, text: String) async {
        log()
    }

    public func listDictations(cursor: String?, limit: Int) async throws -> DictationPage {
        try enter()
        let all = store.withLock { state in
            state.dictations.values.sorted { ($0.createdAt, $0.id) > ($1.createdAt, $1.id) }
        }
        let (items, next) = MockSearch.page(
            all, cursor: cursor, limit: limit,
            key: { MockSearch.Key(at: $0.createdAt.unixMs, kind: "", id: $0.id) },
            token: { "\($0.createdAt.unixMs):\($0.id)" })
        return DictationPage(items: items, next: next)
    }

    public func deleteDictation(id: String) async throws {
        try enter()
        _ = store.withLock { $0.dictations.removeValue(forKey: id) }
    }

    public func listSpeechModels() async throws -> [SpeechModelOption] {
        try enter()
        return store.withLock { $0.speechModels }
    }

    public func getAppleSpeechStatus() async throws -> AppleSpeechStatus {
        try enter()
        return AppleSpeechStatus(available: true, authorization: "authorized", installed: true, languages: ["en"])
    }

    public func requestAppleSpeechAccess() async throws -> Bool {
        try enter()
        return true
    }

    public func prepareAppleSpeech() async throws { try enter() }

    // MARK: Search

    public func getIndexStats() async throws -> IndexStats {
        try enter()
        return store.withLock {
            IndexStats(
                indexedMeetings: $0.meetings.count, indexedChats: $0.chats.count, transcriptPieces: 0, chatPieces: 0)
        }
    }

    public func listIndexStates(kind: ItemKind) async throws -> [SourceStatus] {
        try enter()
        return []
    }

    public func rebuildIndex(_ scope: IndexScope) async throws {
        try enter()
        send(.indexRebuilt)
    }

    // MARK: Knowledge and memories

    public func findEntities(query: String, kind: String?, limit: Int) async throws -> [Entity] {
        try enter()
        let needle = query.lowercased()
        return store.withLock { state in
            state.entities.values.map(\.entity)
                .filter { kind == nil || $0.entityType == kind }
                .filter { needle.isEmpty || $0.name.lowercased().contains(needle) }
                .prefix(limit).map(\.self)
        }
    }

    public func listEntityCards(query: String, kind: String?, limit: Int) async throws -> [EntityCard] {
        let found = try await findEntities(query: query, kind: kind, limit: limit)
        return store.withLock { state in
            found.compactMap { entity in
                guard let detail = state.entities[entity.id] else { return nil }
                let todos = detail.openTodos.filter { state.todos[$0.id]?.completed != true }
                let line =
                    todos.first.map(EntityCard.Line.todo) ?? detail.facts.first.map(EntityCard.Line.fact)
                    ?? (detail.belongsTo ?? detail.relations.first).map(EntityCard.Line.relation)
                return EntityCard(
                    entity: entity, isSelf: entity.id == state.selfId,
                    role: detail.profile.role, organization: detail.profile.organization,
                    lastMeeting: detail.meetings.first, line: line, openTodos: todos.count,
                    lateTodos: todos.count { $0.section == .overdue })
            }
        }
    }

    public func getEntity(id: String) async throws -> EntityDetail? {
        try enter()
        return store.withLock { $0.entities[id] }
    }

    public func prepareMeeting(for event: CalendarEvent) async throws -> [PersonBrief] {
        try enter()
        return store.withLock { $0.personBriefs }
    }

    /// The demo's Overview: its own calendar and brief, its to-dos sorted as Rust sorts them, roughly.
    public func getOverview() async throws -> Overview {
        let calendar = Calendar.current
        let today = calendar.startOfDay(for: .now)
        let tomorrow = (calendar.date(byAdding: .day, value: 1, to: today) ?? today).timeIntervalSince1970 * 1000
        let week = try await listUpcoming(start: today, end: today.addingTimeInterval(7 * 86_400))
        let now = Date().timeIntervalSince1970 * 1000
        var meetings = week.events.filter { !$0.event.isAllDay && $0.event.endMs > now }
        let next = meetings.isEmpty ? nil : meetings.removeFirst()
        var briefs: [PersonBrief] = []
        if let next { briefs = try await prepareMeeting(for: next.event) }
        return store.withLock { state in
            let open = state.todos.values.filter { !$0.completed }.sorted { $0.createdAt < $1.createdAt }
            let mine = open.filter { ($0.owner ?? "").isEmpty || $0.owner == "You" }
            let theirs = Dictionary(grouping: open.filter { !mine.contains($0) }) { $0.owner ?? "" }
            let failed = state.meetings.values.map(\.row).filter {
                if case .failed = $0.phase { true } else { false }
            }
            let late = mine.filter { $0.section == .overdue }
            let results = state.routineRuns.filter { $0.chatId != nil && (!$0.seen || $0.waiting > 0) }
            return Overview(
                toApprove: results.filter { $0.waiting > 0 }, newResults: results.filter { $0.waiting == 0 },
                late: late,
                dueToday: mine.filter { $0.section == .today }, failed: failed,
                waiting: theirs.keys.sorted().map { WaitingOn(owner: $0, todos: theirs[$0] ?? []) },
                discussed: Array(state.entities.values.map(\.entity).sorted { $0.meetings > $1.meetings }.prefix(6)),
                needsYou: late.count + failed.count + results.count { $0.waiting > 0 },
                calendar: week.enabled ? .shown : .off,
                next: next.map { NextUp(meeting: $0, isToday: $0.event.startMs < tomorrow, briefs: briefs) },
                laterToday: meetings.filter { $0.event.startMs < tomorrow },
                thisWeek: meetings.filter { $0.event.startMs >= tomorrow })
        }
    }

    /// The demo's cards from its Overview, in Rust's order, roughly.
    public func getStartPage() async throws -> StartPage {
        guard !store.withLock({ $0.general.hideStartCards }) else { return StartPage() }
        let overview = try await getOverview()
        let meeting = overview.next.map { StartCard.meeting($0.meeting) }
        let isToday = overview.next?.isToday == true
        let cards: [StartCard?] = [
            isToday ? meeting : nil, overview.toApprove.first.map(StartCard.approval),
            overview.newResults.first.map(StartCard.result), overview.dueToday.first.map(StartCard.todo),
            isToday ? nil : meeting,
        ]
        let isNew = store.withLock { $0.meetings.isEmpty }
        let firstSteps: [StartCard] = isNew ? [.firstRecording, .connectCalendar] : []
        return StartPage(cards: Array((cards.compactMap(\.self) + firstSteps).prefix(3)))
    }

    public func getMeetingRelations(meetingId: String) async throws -> MeetingRelations {
        try enter()
        return store.withLock {
            $0.meetingRelations[meetingId] ?? MeetingRelations(entities: [], shared: [], similar: [])
        }
    }

    public func listHeardNames(query: String, limit: Int) async throws -> [HeardName] {
        try enter()
        let needle = query.lowercased()
        return store.withLock { state in
            Array(
                state.heardNames.filter { needle.isEmpty || $0.name.lowercased().contains(needle) }.prefix(limit))
        }
    }

    public func linkName(meetingId: String, heard: EntityRef, entity: String?) async throws {
        try enter()
        store.withLock { state in
            let id = entity ?? UUID().uuidString
            if state.entities[id] == nil {
                let added = Entity(id: id, name: heard.name, entityType: heard.entityType, meetings: 1)
                state.entities[id] = EntityDetail(blank: added, profile: EntityProfile(name: heard.name))
            }
            guard let linked = state.entities[id]?.entity else { return }
            state.meetingRelations[meetingId]?.mentioned.removeAll { $0 == heard }
            if state.meetingRelations[meetingId]?.entities.contains(where: { $0.id == id }) == false {
                state.meetingRelations[meetingId]?.entities.append(linked)
            }
            state.heardNames.removeAll { $0.name == heard.name && $0.entityType == heard.entityType }
        }
        send(.entitiesChanged)
    }

    public func unlinkEntity(meetingId: String, entity: String) async throws {
        try enter()
        store.withLock { $0.meetingRelations[meetingId]?.unlink(entity) }
        send(.entitiesChanged)
    }

    public func attachEvent(meetingId: String, event: CalendarEvent?) async throws {
        try enter()
        store.withLock { $0.meetings[meetingId]?.calendarEventId = event?.eventId }
        send(.meetingUpdated(meetingId: meetingId))
        send(.entitiesChanged)
    }

    public func removeEntity(id: String) async throws {
        try enter()
        store.withLock { state in
            state.entities.removeValue(forKey: id)
            for meeting in state.meetingRelations.keys { state.meetingRelations[meeting]?.unlink(id) }
        }
        send(.entitiesChanged)
    }

    public func mergeEntities(keep: String, other: String) async throws {
        try enter()
        _ = store.withLock { $0.entities.removeValue(forKey: other) }
        send(.entitiesChanged)
    }

    public func saveEntity(_ edit: EntityEdit) async throws -> SavedEntity {
        try enter()
        let saved: SavedEntity = store.withLock { state in
            let own = edit.id ?? (edit.isSelf ? state.selfId : nil)
            let names = Set(([edit.profile.name] + edit.profile.otherNames).map { $0.lowercased() })
            let same = state.entities.values.map(\.entity).filter {
                $0.id != own && $0.entityType == edit.entityType && names.contains($0.name.lowercased())
            }
            guard same.isEmpty || edit.combine else { return .known(same) }
            let id = own ?? same.first?.id ?? UUID().uuidString
            for other in same where other.id != id { state.entities.removeValue(forKey: other.id) }
            let entity = Entity(
                id: id, name: edit.profile.name, entityType: edit.entityType,
                meetings: state.entities[id]?.entity.meetings ?? 0)
            var detail =
                state.entities[id]
                ?? EntityDetail(blank: entity, profile: edit.profile)
            (detail.entity, detail.profile) = (entity, edit.profile)
            state.entities[id] = detail
            if edit.isSelf { state.selfId = id }
            return .saved(id: id)
        }
        send(.entitiesChanged)
        return saved
    }

    public func getSelf() async throws -> Entity? {
        try enter()
        return store.withLock { state in state.selfId.flatMap { state.entities[$0]?.entity } }
    }

    public func getSelfQuestion() async throws -> SelfQuestion? {
        try enter()
        return store.withLock { state in
            guard state.selfId == nil, !state.entities.isEmpty else { return nil }
            return SelfQuestion(guess: state.selfGuess.flatMap { state.entities[$0]?.entity })
        }
    }

    public func getTodoOwner(id: String) async throws -> Entity? {
        try enter()
        return store.withLock { state in
            state.entities.values.first { $0.openTodos.contains { $0.id == id } }?.entity
        }
    }

    public func setSelf(person: String) async throws {
        try enter()
        store.withLock { $0.selfId = person }
        send(.entitiesChanged)
    }

    public func getKnowledgeGraph(focus: String?, limit: Int) async throws -> KnowledgeGraph {
        try enter()
        return store.withLock { $0.knowledgeGraph }
    }

    public func getMemoryGraph() async throws -> MemoryGraph {
        try enter()
        return store.withLock { MemoryGraph(entities: $0.memoryEntities, memories: Array($0.memories.values)) }
    }

    public func saveMemory(_ input: MemoryInput) async throws -> Memory {
        try enter()
        defer { send(.entitiesChanged) }
        return store.withLock { state in
            let now = Date()
            let id = input.id ?? UUID().uuidString
            var entityId: String?
            if let about = input.about {
                if let entity = state.memoryEntities.first(where: {
                    $0.name == about.name && $0.entityType == about.entityType
                }) {
                    entityId = entity.id
                } else {
                    let entity = MemoryEntity(
                        id: UUID().uuidString, name: about.name, entityType: about.entityType, createdAt: now,
                        updatedAt: now)
                    state.memoryEntities.append(entity)
                    entityId = entity.id
                }
            }
            let memory = Memory(
                id: id, text: input.text, source: input.source, entityId: entityId, pinned: input.pinned,
                createdAt: state.memories[id]?.createdAt ?? now, updatedAt: now)
            state.memories[id] = memory
            return memory
        }
    }

    public func deleteMemory(id: String) async throws {
        try enter()
        _ = store.withLock { $0.memories.removeValue(forKey: id) }
        send(.entitiesChanged)
    }

    public func deleteAllMemories() async throws {
        try enter()
        store.withLock {
            $0.memories = [:]
            $0.memoryEntities = []
        }
        send(.entitiesChanged)
    }

    // MARK: Library

    public func listGallery(kind: GalleryKind, tag: String?, before: ItemCursor?, limit: Int) async throws
        -> [GalleryItem]
    {
        try enter()
        return store.withLock { state in
            state.galleryItems(kind: kind, tag: tag)
                .sorted { ($0.createdAt, $0.id) > ($1.createdAt, $1.id) }
                .filter { item in before.map { (item.createdAt, item.id) < ($0.at, $0.id) } ?? true }
                .prefix(limit).map { $0 }
        }
    }

    public func countGallery(kind: GalleryKind, tag: String?) async throws -> Int {
        try enter()
        return store.withLock { $0.galleryItems(kind: kind, tag: tag).count }
    }

    public func getGalleryItem(path: String) async throws -> GalleryItem? {
        try enter()
        return store.withLock { state in
            state.gallery.values.first { $0.path == path }
                ?? state.galleryItems(kind: .artifact, tag: nil).first { $0.path == path }
        }
    }

    public func listKnowledge(show: KnowledgeShow, before: ItemCursor?, limit: Int) async throws -> [KnowledgeFile] {
        try enter()
        return store.withLock { state in
            Self.knowledgeFiles(state, show: show)
                .filter { file in before.map { (file.addedAt, file.id) < ($0.at, $0.id) } ?? true }
                .prefix(limit).map { $0 }
        }
    }

    public func countKnowledge(show: KnowledgeShow) async throws -> Int {
        try enter()
        return store.withLock { Self.knowledgeFiles($0, show: show).count }
    }

    public func searchKnowledge(query: String, show: KnowledgeShow, cursor: String?, limit: Int) async throws
        -> KnowledgePage
    {
        try enter()
        let files = store.withLock { Self.knowledgeFiles($0, show: show) }
        let sources = files.map { MockSearch.Source(kind: .file, id: $0.id, title: $0.name, text: "", at: $0.addedAt) }
        let page = MockSearch.search(sources, query: query, kinds: [.file], cursor: cursor, limit: limit)
        let byId = Dictionary(files.map { ($0.id, $0) }) { first, _ in first }
        return KnowledgePage(
            hits: page.hits.compactMap { hit in byId[hit.id].map { KnowledgeHit(file: $0, nameRanges: hit.titleRanges) }
            },
            next: page.next)
    }

    /// The kept files `show` picks, newest first.
    private static func knowledgeFiles(_ state: MockState, show: KnowledgeShow) -> [KnowledgeFile] {
        state.assets.values.filter { $0.kind == "file" }.map(knowledgeFile).filter(show.picks)
            .sorted { ($0.addedAt, $0.id) > ($1.addedAt, $1.id) }
    }

    public func getKnowledgeFile(path: String) async throws -> KnowledgeFile? {
        try enter()
        return store.withLock {
            $0.assets.values.first { $0.path == path && $0.kind == "file" }.map(Self.knowledgeFile)
        }
    }

    /// A mock file as Knowledge lists it: its file name, an unknown type, not indexed.
    private static func knowledgeFile(_ asset: Asset) -> KnowledgeFile {
        KnowledgeFile(
            id: asset.id, path: asset.path, name: URL(filePath: asset.path).lastPathComponent,
            mediaType: "application/octet-stream", addedAt: asset.createdAt)
    }

    public func findKeptFile(source: URL) async throws -> String? {
        try enter()
        return nil
    }

    public func hasAsset(path: String) async throws -> Bool {
        try enter()
        return store.withLock { $0.assets.values.contains { $0.path == path } }
    }

    /// Keeps a sample file in Knowledge.
    private func addFile(path: String, meta: String) throws {
        try enter()
        let id = UUID().uuidString
        store.withLock { state in
            state.assets[id] = Asset(
                id: id, kind: "file", path: path, previewPath: nil, durationSeconds: nil, meta: meta, createdAt: Date())
        }
        send(.fileAdded(assetId: id))
    }

    public func keepAsset(path: String) async throws { try enter() }

    public func addToKnowledge(source: URL, mediaType: String, pictures: Bool) async throws -> String {
        let path = "assets/\(UUID().uuidString).\(source.pathExtension)"
        let meta = #"{"name":"\#(source.lastPathComponent)","mediaType":"\#(mediaType)","pictures":\#(pictures)}"#
        try addFile(path: path, meta: meta)
        return path
    }

    public func setFilePictures(path: String, on: Bool) async throws { try enter() }

    public func saveToKnowledge(title: String, text: String) async throws -> String {
        let path = "assets/\(UUID().uuidString).md"
        let meta = #"{"name":"\#(title).md","mediaType":"text/markdown","note":true}"#
        try addFile(path: path, meta: meta)
        return path
    }

    public func saveKnowledgeText(path: String, text: String) async throws { try enter() }

    public func makeDraftPath(path: String) async throws -> URL {
        try enter()
        return fileURL(path: path).deletingPathExtension().appendingPathExtension("saving")
    }

    public func commitMarkup(path: String) async throws {
        try enter()
        _ = try FileManager.default.replaceItemAt(fileURL(path: path), withItemAt: try await makeDraftPath(path: path))
    }

    public func getMarkupStyle() async throws -> MarkupStyle {
        try enter()
        return MarkupStyle(textMark: .yellow, border: .red, fill: nil, lineWidth: 2, textSize: 14)
    }

    public func saveMarkupStyle(_ style: MarkupStyle) async throws { try enter() }

    public func bringFile(_ url: URL) async {}

    public func fileURL(path: String) -> URL {
        URL(filePath: "/tmp/mock/\(path)")
    }

    public func findArtifact(path: String) async throws -> Artifact? {
        try enter()
        return store.withLock { $0.artifacts.values.first { $0.artifact.path == path }?.artifact }
    }

    public func getArtifact(id: String) async throws -> ArtifactDetail {
        try enter()
        guard let page = store.withLock({ $0.artifacts[id] }) else { throw notFound("artifact") }
        return page
    }

    public func listChatArtifacts(chatId: String) async throws -> [Artifact] {
        try enter()
        return store.withLock { state in
            state.artifacts.values.map(\.artifact).filter { $0.chatId == chatId }
                .sorted { $0.createdAt < $1.createdAt }
        }
    }

    public func listArtifactTags() async throws -> [String] {
        try enter()
        return store.withLock { Set($0.artifacts.values.flatMap(\.artifact.tags)).sorted() }
    }

    public func saveArtifact(id: String, basedOn: Int, content: String) async throws -> Artifact {
        try enter()
        let saved = try store.withLock { try $0.changeArtifact(id: id, basedOn: basedOn) { _ in content } }
        send(.assetsChanged(kind: "artifact"))
        return saved
    }

    public func restoreArtifact(id: String, basedOn: Int, version: Int) async throws -> Artifact {
        try enter()
        let restored = try store.withLock { state in
            try state.changeArtifact(id: id, basedOn: basedOn) { $0.artifactPages[id]?[version] }
        }
        send(.assetsChanged(kind: "artifact"))
        return restored
    }

    public func setArtifactTitle(id: String, title: String) async throws {
        try enter()
        store.withLock { $0.artifacts[id]?.artifact.title = title }
        send(.assetsChanged(kind: "artifact"))
    }

    public func setArtifactTags(id: String, tags: [String]) async throws {
        try enter()
        store.withLock { $0.artifacts[id]?.artifact.tags = tags }
        send(.assetsChanged(kind: "artifact"))
    }

    public func exportArtifact(id: String) async throws -> String {
        try await getArtifact(id: id).content
    }

    public func artifactRuntimeFile(name: String) async -> Data? { nil }

    public func deleteAsset(id: String) async throws {
        try enter()
        let (item, artifact) = store.withLock { state in
            state.assets.removeValue(forKey: id)
            return (state.gallery.removeValue(forKey: id), state.artifacts.removeValue(forKey: id))
        }
        if item != nil { send(.assetsChanged(kind: "audio")) }
        if artifact != nil { send(.assetsChanged(kind: "artifact")) }
    }

    public func readPageWords(path: String, page: Int) async throws -> [PageWord] {
        try enter()
        return []
    }

    public func getDocumentPages(path: String) async throws -> DocumentPages {
        try enter()
        return DocumentPages(name: URL(filePath: path).lastPathComponent, pages: ["Page one."])
    }

    // MARK: Local models, usage, voices

    public func listLocalModels() async throws -> [LocalModel] {
        try enter()
        return store.withLock { $0.localModels }
    }

    public func getActivity() async -> ActivityView {
        log()
        let items = store.withLock { $0.activity }
        return ActivityView(
            items: items,
            summary: ActivitySummary(
                count: items.count, running: items.contains { !$0.status.isSettled },
                failed: items.contains { $0.status == .failed }))
    }

    public func getMenuBarModel() async throws -> MenuBarModel {
        try enter()
        return store.withLock { $0.menuBar }
    }

    public func recordNextMeeting(occurrence: String, join: Bool) async { log() }

    public func clearFinishedActivity() async {
        log()
        store.withLock { $0.activity.removeAll { $0.status.isSettled } }
        send(.activityChanged)
    }

    public func startModelDownload(id: String) async throws {
        try enter()
        store.withLock { state in
            if let index = state.localModels.firstIndex(where: { $0.id == id }) {
                state.localModels[index].downloading = true
            }
        }
        send(.modelDownloadProgressed(modelId: id, downloadedBytes: 0, totalBytes: 100))
    }

    public func cancelModelDownload(id: String) async throws {
        try enter()
        store.withLock { state in
            if let index = state.localModels.firstIndex(where: { $0.id == id }) {
                state.localModels[index].downloading = false
            }
        }
    }

    public func deleteModel(id: String) async throws {
        try enter()
        store.withLock { state in
            if let index = state.localModels.firstIndex(where: { $0.id == id }) {
                state.localModels[index].installed = false
            }
        }
    }

    public func getModelMemory(id: String, contextTokens: Int, kvType: KvType) async throws -> Int {
        try enter()
        return contextTokens * 1024
    }

    public func getFreeSpace() async throws -> Int {
        try enter()
        return 100_000_000_000
    }

    public func isEngineRestartPending() async -> Bool { store.withLock { $0.engineRestartPending } }

    public func restartEngine() async throws {
        try enter()
        store.withLock { $0.engineRestartPending = false }
    }

    public func setModelDirectory(_ dir: String?) async throws -> Bool {
        try enter()
        store.withLock { $0.modelDirectory = dir }
        return true
    }

    public func summarizeUsage(_ query: UsageQuery) async throws -> UsageSummary {
        try enter()
        return UsageSummary(
            totalCost: 0, totalInputTokens: 0, totalOutputTokens: 0, totalCacheReadTokens: 0, totalCalls: 0,
            unpricedCalls: 0, byProviderModel: [], byCategory: [], byTool: [], trend: [], trendByModel: [],
            trendByUseCase: [], byModelUseCase: [])
    }

    public func listSessionUsage(sessionId: String) async throws -> [SessionUsage] {
        try enter()
        return []
    }

    /// The demo backend (it has meetings) shows a sample week; an empty one has no usage.
    public func getUsageReport(period: UsagePeriod, offset: Int, split: UsageSplit) async throws -> UsageReport {
        try enter()
        return store.withLock { $0.meetings.isEmpty } ? UsageReport() : .demo()
    }

    public func getUsagePart(
        period: UsagePeriod, offset: Int, split: UsageSplit, key: String
    ) async throws -> UsagePartPage {
        try enter()
        throw notFound("usage part")
    }

    public func listUsageTools(period: UsagePeriod, offset: Int) async throws -> [ToolUsage] {
        try enter()
        return []
    }

    public func checkModelPrice(inputPer1m: Double?, outputPer1m: Double?, perMinute: Double?) -> PriceProblem? { nil }

    public func listModelPrices() async throws -> [PriceRow] {
        try enter()
        return []
    }

    public func listVoices(engine: ReadAloudEngine) async throws -> VoiceList {
        try enter()
        await wait()
        return store.withLock {
            $0.voices[engine] ?? VoiceList(voices: [Voice(id: "default", name: "Default")], source: .device)
        }
    }

    public func refreshVoices(engine: ReadAloudEngine) async throws {
        try enter()
    }

    public func speakReply(requestId: UInt64, text: String) async throws {
        try enter()
        send(.speechChunkStarted(requestId: requestId, index: 0, text: text))
        try? await Task.sleep(for: Self.demoWordGap)
        send(.speechFinished(requestId: requestId))
    }

    public func speakSample(engine: ReadAloudEngine, voice: String?) async throws {
        try enter()
        let length = store.withLock { $0.sampleLengths.isEmpty ? .zero : $0.sampleLengths.removeFirst() }
        try? await Task.sleep(for: length)
    }

    public func saveSpeech(text: String) async throws -> String {
        try enter()
        let item = GalleryItem(
            id: UUID().uuidString, kind: .audio, path: "assets/\(UUID().uuidString).wav", createdAt: Date(), text: text)
        store.withLock { $0.gallery[item.id] = item }
        send(.assetsChanged(kind: "speech"))
        return item.path
    }

    public func stopSpeech() { log() }

    // MARK: Providers (typed rows kept as stored; no rules: statuses and checks are canned)

    public func listProviderSettings(scan: ProviderScan) async throws -> ProviderSettings {
        try enter()
        await wait()
        return store.withLock { $0.providerSettings }
    }

    public func updateProviders(_ change: ProviderChange) async throws {
        try enter()
        let provider: String
        switch change {
        case .setActive(let p, _), .setApiKey(let p, _), .setBaseUrl(let p, _), .setServerApp(let p, _),
            .addModel(let p, _), .removeModel(let p, _), .renameModel(let p, _, _), .setModelOverride(let p, _, _, _),
            .setModelPrice(let p, _, _, _, _):
            provider = p
        }
        store.withLock { state in
            state.editProvider(provider) { row in
                switch change {
                case .setActive(_, let on): row.active = on
                case .setApiKey(_, let key): row.apiKey = key
                case .setBaseUrl(_, let url): row.baseUrl = url
                case .setServerApp(_, let app): row.serverApp = app
                case .addModel(_, let model): row.models.append(ProviderModel(id: model, name: model))
                case .removeModel(_, let model): row.models.removeAll { $0.id == model }
                case .renameModel(_, let model, let name):
                    if let i = row.models.firstIndex(where: { $0.id == model }) { row.models[i].displayName = name }
                case .setModelOverride, .setModelPrice: break
                }
            }
        }
        send(.providersChanged(provider: provider))
    }

    public func testProvider(_ provider: String) async throws -> ConnectionCheck {
        try enter()
        await wait()
        return store.withLock { state in
            let check =
                state.connectionChecks[provider]
                ?? ConnectionCheck(ok: true, at: Date(), models: state.providerModels[provider]?.count ?? 0)
            state.editProvider(provider) { $0.check = check }
            return check
        }
    }

    public func deleteProvider(_ provider: String) async throws {
        try enter()
        store.withLock { state in
            state.providerSettings.providers.removeAll { $0.provider == provider }
            state.providerSettings.servers.removeAll { $0.provider == provider }
        }
    }

    public func listProviderModels(_ provider: String) async throws -> [ProviderModel] {
        try enter()
        return store.withLock { $0.providerModels[provider] ?? [] }
    }

    public func addLocalServer(address: String) async throws -> AddServerOutcome {
        try enter()
        return store.withLock { state in
            if let outcome = state.addServerOutcome { return outcome }
            if let found = state.providerSettings.servers.first(where: { $0.baseUrl == address }) {
                state.editProvider(found.provider) { row in
                    row.saved = true
                    row.active = true
                    row.status = .on
                }
                return .saved(provider: found.provider)
            }
            let id = "local:\(address)"
            if !state.providerSettings.servers.contains(where: { $0.provider == id }) {
                state.providerSettings.servers.append(
                    ProviderSetting(
                        provider: id, kind: .server, title: address, saved: true, active: true))
            }
            return .saved(provider: id)
        }
    }

    public func listModelChoices(_ job: ModelJob) async throws -> ModelChoices {
        try enter()
        return store.withLock { $0.modelChoices[job] ?? ModelChoices(groups: []) }
    }

    public func getEngineSettings() async throws -> EngineSettings {
        try enter()
        return store.withLock { state in
            var engine = state.engine
            engine.restartPending = state.engineRestartPending
            return engine
        }
    }

    public func updateEngine(_ change: EngineChange) async throws {
        try enter()
        store.withLock { state in
            switch change {
            case .setIdleMinutes(let v): state.engine.idleMinutes = v
            case .setMemoryMarginMib(let v): state.engine.memoryMarginMib = v
            case .setCacheRamMib(let v): state.engine.cacheRamMib = v
            case .setModelsMax(let v): state.engine.modelsMax = v
            }
        }
        send(.settingChanged(.onDeviceEngine))
    }

    public func getAppleIntelligenceStatus() async -> OnDeviceAvailability { store.withLock { $0.appleIntelligence } }

    // MARK: Skills

    public func listSkills() async throws -> [Skill] {
        try enter()
        return store.withLock { $0.skills }
    }

    /// Keeps the list in step; no rules (the canned problem, when set, comes back instead).
    public func saveSkill(_ draft: SkillDraft) async throws -> SkillProblem? {
        try enter()
        let problem = store.withLock { state -> SkillProblem? in
            if let problem = state.skillProblem { return problem }
            var skill = Skill(
                id: draft.id ?? UUID().uuidString, name: draft.name, description: draft.description, body: draft.body)
            if let i = state.skills.firstIndex(where: { $0.id == skill.id }) {
                skill.enabled = state.skills[i].enabled
                state.skills[i] = skill
            } else {
                state.skills.insert(skill, at: 0)
            }
            return nil
        }
        if problem == nil { send(.skillsChanged) }
        return problem
    }

    public func setSkillEnabled(id: String, enabled: Bool) async throws {
        try enter()
        store.withLock { state in
            if let i = state.skills.firstIndex(where: { $0.id == id }) { state.skills[i].enabled = enabled }
        }
        send(.skillsChanged)
    }

    public func deleteSkill(id: String) async throws {
        try enter()
        store.withLock { $0.skills.removeAll { $0.id == id } }
        send(.skillsChanged)
    }

    public func duplicateSkill(id: String) async throws -> SkillProblem? {
        try enter()
        guard let skill = store.withLock({ $0.skills.first { $0.id == id } }) else { throw notFound("skill") }
        return try await saveSkill(
            SkillDraft(name: skill.name + " 2", description: skill.description, body: skill.body))
    }

    public func readSkillFile(path: String) async throws -> SkillFile? {
        try enter()
        return store.withLock { $0.skillFile }
    }

    public func exportSkill(id: String) async throws -> SkillExport {
        try enter()
        guard let skill = store.withLock({ $0.skills.first { $0.id == id } }) else { throw notFound("skill") }
        return SkillExport(fileName: skill.name, text: skill.body)
    }

    public func getPersonalization() async throws -> Personalization {
        try enter()
        return store.withLock { $0.personalization }
    }

    /// Keeps the stored record in step with the change; no rules (the canned problem, when set, comes back instead).
    public func updatePersonalization(_ change: PersonalizationChange) async throws -> PersonalizationProblem? {
        try enter()
        return store.withLock { state in
            if let problem = state.personalizationProblem { return problem }
            switch change {
            case .setLength(let v): state.personalization.length = v
            case .setTone(let v): state.personalization.tone = v
            case .setFormat(let v): state.personalization.format = v
            case .setCustomInstructions(let v): state.personalization.customInstructions = v
            case .setMemoryEnabled(let v):
                state.personalization.memoryEnabled = v
                state.chatTools.memory.on = v
            case .setRecognitionBoost(let v): state.personalization.recognitionBoost = v
            case .setLanguageSpoken(let code, let spoken):
                for i in state.personalization.languages.indices where state.personalization.languages[i].code == code {
                    state.personalization.languages[i].spoken = spoken
                }
            case .setSpeechScript(let v): state.personalization.speech?.script = v
            case .saveTerm(let previous, let term, let soundsLike):
                let entry = VocabularyTerm(
                    term: term,
                    soundsLike: soundsLike.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) })
                if let previous, let i = state.personalization.vocabulary.firstIndex(where: { $0.term == previous }) {
                    state.personalization.vocabulary[i] = entry
                } else {
                    state.personalization.vocabulary.append(entry)
                }
            case .deleteTerm(let term): state.personalization.vocabulary.removeAll { $0.term == term }
            case .setTemplate, .tune: break
            }
            return nil
        }
    }

    public func getModelTuning() async throws -> ModelTuningSettings {
        try enter()
        return store.withLock { $0.modelTuning }
    }

    public func getSystemPromptPreview() async throws -> String {
        try enter()
        return "You are Roci."
    }

    public func getMcpSettings() async throws -> McpSettings {
        try enter()
        return store.withLock { $0.mcp }
    }

    /// Keeps the stored rows in step with the change; no rules (statuses stay as stored).
    public func updateMcp(_ change: McpChange) async throws -> McpUpdate {
        try enter()
        store.withLock { state in
            switch change {
            case .setAllowAllTools(let on):
                state.mcp.allowAllTools = on
                state.chatTools.askBeforeRunning = !on
            case .setToolTimeout(let s): state.mcp.toolTimeoutSeconds = s
            case .setMaxToolCalls(let n): state.mcp.maxToolCalls = n
            case .setMaxOutput(let n): state.mcp.maxOutputChars = n
            case .saveServer(let name, let previous, let entry):
                if let i = state.mcp.servers.firstIndex(where: { $0.name == (previous ?? name) }) {
                    state.mcp.servers[i].name = name
                    state.mcp.servers[i].entry = entry
                } else {
                    state.mcp.servers.append(McpServerRow(name: name, entry: entry, active: true))
                }
            case .deleteServer(let name): state.mcp.servers.removeAll { $0.name == name }
            case .setActive(let name, let on):
                if let i = state.mcp.servers.firstIndex(where: { $0.name == name }) { state.mcp.servers[i].active = on }
            case .setTrusted(let name, let on):
                if let i = state.mcp.servers.firstIndex(where: { $0.name == name }) {
                    state.mcp.servers[i].trusted = on
                }
            }
        }
        return store.withLock { $0.mcpUpdate }
    }

    public func getMcpServerJson(_ name: String) async throws -> String {
        try enter()
        return "{ \"\(name)\": {} }"
    }

    public func getMcpConfigJson() async throws -> String {
        try enter()
        return store.withLock { $0.mcpConfig }
    }

    public func saveMcpServersJson(_ text: String, replacing: String?) async throws -> McpJsonOutcome {
        try enter()
        return store.withLock { $0.mcpJsonOutcome }
    }

    public func saveMcpConfigJson(_ text: String) async throws -> McpJsonOutcome {
        try enter()
        return store.withLock { $0.mcpJsonOutcome }
    }

    public func listMcpServers() async -> [McpServer] { store.withLock { $0.mcpServers } }

    public func listMcpTools() async -> [McpTool] { store.withLock { $0.mcpTools } }

    public func getChatTools(chatId: String?) async throws -> ChatToolsMenu {
        try enter()
        return store.withLock { $0.chatTools }
    }

    public func getAttachOptions(chatId: String?) async throws -> AttachOptions {
        try enter()
        return store.withLock { $0.attachOptions }
    }

    public func getChatUsage(chatId: String) async throws -> ChatUsage? {
        try enter()
        return store.withLock { $0.chatUsage }
    }

    public func cancelMcpToolCall(cancellationToken: String) { log() }

    public func answerMcpApproval(callId: String, decision: McpDecision) async throws { try enter() }

    public func noteNetworkRestored() async { log() }

    public func getMcpHostStatus() async -> McpHostStatus {
        McpHostStatus(
            listening: true, clients: 0, agents: [],
            launch: McpLaunch(
                name: "roci", command: "/Applications/Roci.app/Contents/MacOS/Roci", args: ["mcp"],
                shellLine: "/Applications/Roci.app/Contents/MacOS/Roci mcp"))
    }

    public func listCodingAgents() async throws -> [CodingAgent] {
        try enter()
        return store.withLock { $0.codingAgents }
    }

    public func registerCodingAgent(_ agent: CodingAgentKind, replaceExisting: Bool) async throws -> RegistrationReport
    {
        try enter()
        return RegistrationReport(status: setRegistration(agent, .current), backups: [], commandsRun: [])
    }

    public func unregisterCodingAgent(_ agent: CodingAgentKind) async throws -> RegistrationReport {
        try enter()
        return RegistrationReport(status: setRegistration(agent, .none), backups: [], commandsRun: [])
    }

    private func setRegistration(_ agent: CodingAgentKind, _ registration: Registration) -> CodingAgent {
        store.withLock { state in
            let status = CodingAgent(
                id: agent, installed: true, registration: registration, configPath: "~/.\(agent.rawValue)",
                available: true)
            if let index = state.codingAgents.firstIndex(where: { $0.id == agent }) {
                state.codingAgents[index] = status
            } else {
                state.codingAgents.append(status)
            }
            return status
        }
    }

    // MARK: Settings, system

    public func getGeneral() async throws -> GeneralSettings {
        try enter()
        return store.withLock { $0.general }
    }

    public func updateGeneral(_ change: GeneralChange) async throws {
        try enter()
        let key: SettingKey = store.withLock { state in
            switch change {
            case .setHideToolCalls(let on):
                state.general.hideToolCalls = on
                return .hideToolCalls
            case .setShowModelAvatars(let on):
                state.general.showModelAvatars = on
                return .showModelAvatars
            case .setHideStartCards(let on):
                state.general.hideStartCards = on
                return .hideStartCards
            case .setCaptureSource(let source):
                state.general.captureSource = source
                return .defaultAudioSource
            case .setTranscribe(let when):
                state.general.transcribe = when
                return .liveTranscription
            case .setImportsAtOnce(let count):
                state.general.importsAtOnce = count
                return .jobProcessing
            case .setRefineSearch(let on):
                state.general.refineSearch = on
                return .refineSearch
            case .setSilenceCheckMinutes(let minutes):
                state.general.silenceCheckMinutes = minutes
                return .silenceCheckMinutes
            case .setOnboarded(let done):
                state.general.onboarded = done
                return .onboarding
            }
        }
        send(.settingChanged(key))
    }

    public func getDefaultModels() async throws -> DefaultModels {
        try enter()
        return store.withLock { state in
            var models = state.defaultModels
            models.summaryModel = models.analyzeModel.isEmpty ? models.chatModel : models.analyzeModel
            return models
        }
    }

    public func updateDefaultModels(_ change: DefaultModelsChange) async throws {
        try enter()
        let key: SettingKey = store.withLock { state in
            switch change {
            case .setChatModel(let key):
                state.defaultModels.chatModel = key
                return .chatModel
            case .setAnalyzeModel(let key):
                state.defaultModels.analyzeModel = key
                return .analyzeModel
            case .setTranscriptionModel(let model):
                state.defaultModels.transcription = model
                return .transcriptionModel
            case .setImageModel(let model):
                state.defaultModels.image = model
                return .imageModel
            case .setReadAloud(let engine, let voice):
                state.defaultModels.readAloud.engine = engine
                state.defaultModels.readAloud.voice = voice
                return .readAloudEngine
            case .setReadAloudWordTimings(let on):
                state.defaultModels.readAloud.wordTimings.on = on
                return .readAloudWordTimings
            case .setChatTitles(let on):
                state.defaultModels.chatTitles = on
                return .chatTitles
            case .setFollowUps(let on):
                state.defaultModels.followUps = on
                return .followUps
            case .setChatTool(let tool, let on):
                state.chatTools.set(tool, on: on)
                return .chatTools
            case .setMcpTools(let keys, let on):
                state.chatTools.set(keys: keys, on: on)
                return .chatTools
            }
        }
        send(.settingChanged(key))
    }

    public func listDefaultSets() async throws -> [DefaultSetRow] {
        try enter()
        return store.withLock { $0.defaultSets }
    }

    public func reviewDefaultSet(provider: String, set: OnDeviceSet?) async throws -> DefaultSetReview {
        try enter()
        let row = store.withLock { $0.defaultSets.first { $0.provider == provider && $0.set == set } }
        let names: [(ModelChoiceJob, String?)] = [
            (.chat, row?.chat), (.transcription, row?.transcription), (.readAloud, row?.readAloud),
            (.image, row?.images),
        ]
        return DefaultSetReview(jobs: names.map { JobReview(job: $0.0, model: $0.1, name: $0.1) })
    }

    public func applyDefaultSet(provider: String, set: OnDeviceSet?, choices: [JobChoice]) async throws {
        try enter()
        store.withLock { state in
            for i in state.defaultSets.indices {
                state.defaultSets[i].inUse =
                    state.defaultSets[i].provider == provider && state.defaultSets[i].set == set
            }
        }
    }

    public func getModelDirectory() async throws -> String? {
        try enter()
        return store.withLock { $0.modelDirectory }
    }

    public func listPairedDevices() async throws -> [PairedDevice] {
        try enter()
        return store.withLock { $0.pairedDevices }
    }

    public func connectedDevices() -> AsyncStream<Set<String>> {
        AsyncStream { $0.yield(["phone-1"]) }
    }

    public func makePairingInvite() async throws -> PairingInvite {
        try enter()
        return PairingInvite(link: "app://pair?invite=sample", expiresAt: .now + 300)
    }

    public func cancelPairingInvite() async {}

    public func removePairedDevice(id: String) async throws {
        try enter()
        store.withLock { $0.pairedDevices.removeAll { $0.id == id } }
        send(.settingChanged(.pairing))
    }

    public func getKeepsAwake() async throws -> Bool {
        try enter()
        return store.withLock { $0.keepsAwake }
    }

    public func setKeepsAwake(_ on: Bool) async throws {
        try enter()
        store.withLock { $0.keepsAwake = on }
        send(.settingChanged(.pairing))
    }

    public func getNotifications() async throws -> NotificationSettings {
        try enter()
        return store.withLock { $0.notifications }
    }

    public func updateNotifications(_ change: NotificationsChange) async throws {
        try enter()
        store.withLock { state in
            switch change {
            case .setKind(let kind, let on): state.notifications.prefs.on[kind] = on
            case .setMeetingLeadMinutes(let minutes): state.notifications.prefs.meetingLeadMinutes = minutes
            }
        }
        send(.settingChanged(.notifications))
    }

    public func getIntegration(_ kind: IntegrationKind) async throws -> IntegrationSetting {
        try enter()
        return store.withLock { $0.integrations[kind] ?? IntegrationSetting() }
    }

    public func syncReminders(found: [FoundReminder], scheme: String, pullOnly: Bool) async throws -> RemindersPlan? {
        try enter()
        return nil
    }

    public func confirmRemindersWritten(_ writes: [ReminderWrite]) async throws { try enter() }

    public func importRemindersSent(_ todoIds: [String]) async throws { try enter() }

    public func showAppleNote(id: String) async throws { try enter() }

    /// The mock's find: each turn holding the query, any case, as one range over its first occurrence.
    public func findInMeeting(id: String, query: String) async throws -> MeetingMatches {
        let meeting = try storedMeeting(id: id)
        let turns = meeting.turns.map { turn -> [TextRange] in
            guard !query.isEmpty, let range = turn.text.range(of: query, options: .caseInsensitive) else { return [] }
            let start = turn.text.utf8.distance(from: turn.text.startIndex, to: range.lowerBound)
            return [TextRange(start: start, end: start + turn.text[range].utf8.count)]
        }
        return MeetingMatches(turns: turns)
    }

    /// The mock's export: the meeting's title and transcript text, whatever the format.
    public func exportMeeting(id: String, format: MeetingExport.Format, part: MeetingExport.Part) async throws -> String
    {
        let meeting = try storedMeeting(id: id)
        return ([meeting.title] + meeting.turns.map(\.text)).joined(separator: "\n\n")
    }

    public func updateIntegration(_ kind: IntegrationKind, _ change: IntegrationChange) async throws {
        try enter()
        store.withLock { state in
            var setting = state.integrations[kind] ?? IntegrationSetting()
            switch change {
            case .setEnabled(let on): setting.enabled = on
            case .setListId(let id): setting.listId = id
            }
            state.integrations[kind] = setting
        }
    }

    public func getStorageSettings() async throws -> StorageSettings {
        try enter()
        return store.withLock { $0.storage }
    }

    public func updateStorage(_ change: StorageChange) async throws {
        try enter()
        store.withLock { state in
            switch change {
            case .setRetention(let retentionClass, let days):
                if let i = state.storage.retention.firstIndex(where: { $0.retentionClass == retentionClass }) {
                    state.storage.retention[i].days = days
                }
            }
        }
        send(.settingChanged(.storageRetention))
    }

    public func deleteAll(_ retentionClass: RetentionClass) async throws { try enter() }

    public func clearCache() async throws { try enter() }

    public func refreshModelCatalog() async -> Bool {
        log()
        return true
    }

    public func getNotificationStatus() async -> NotificationStatus { store.withLock { $0.notificationStatus } }

    public func requestNotificationPermission() async throws -> NotificationStatus {
        try enter()
        return store.withLock {
            if $0.notificationStatus == .notDetermined { $0.notificationStatus = .authorized }
            return $0.notificationStatus
        }
    }

    public func answerNotification(_ response: NotificationResponse) {
        log()
        send(.notificationAnswered(noticeId: response.id, action: response.action, userInfo: response.userInfo))
    }

    public func listUpcoming(start: Date, end: Date) async throws -> UpcomingWeek {
        try enter()
        return store.withLock { state in
            let (from, to) = (start.timeIntervalSince1970 * 1000, end.timeIntervalSince1970 * 1000)
            let events = state.upcoming.filter { $0.event.endMs >= from && $0.event.startMs <= to }
            return UpcomingWeek(enabled: state.integrations[.calendar]?.enabled == true, events: events)
        }
    }

    public func reportCalendarChanged() {
        log()
        send(.calendarChanged)
    }

    public func snoozeCalendarCall(keys: [String], until: Date) { log() }

    public func listUrlActionLinks(scheme: String) -> [UrlActionLink] {
        [(.record, "record"), (.stop, "stop"), (.show, "show")].map { kind, path in
            UrlActionLink(kind: kind, link: "\(scheme)://\(path)")
        }
    }

    public func getHexStatus() async throws -> HexStatus {
        try enter()
        return HexStatus(running: false, models: [])
    }

    public func getHexSync() async -> HexSyncState {
        HexSyncState(watch: .waiting)
    }

    public func syncHex() async throws -> HexSyncState {
        try enter()
        return HexSyncState(watch: .waiting, lastSyncedAt: Date())
    }

    public func noteAppActive() async { log() }
}

/// A reply's Stop, shared by the stream and its stop button.
private final class StopSignal: Sendable {
    private let flag = Mutex(false)
    var isOn: Bool { flag.withLock { $0 } }
    func turnOn() { flag.withLock { $0 = true } }
}

extension EntityDetail {
    /// A card nothing is known about yet.
    fileprivate init(blank entity: Entity, profile: EntityProfile) {
        self.init(
            entity: entity, profile: profile, facts: [], factCount: 0, memoryCount: 0, openTodos: [],
            openTodoCount: 0, yourTodos: [], yourTodoCount: 0, lastMeeting: nil, belongsTo: nil, relations: [],
            relationCount: 0, meetings: [])
    }
}

extension MeetingRelations {
    /// The meeting keeps the name of `id`, no one's now.
    fileprivate mutating func unlink(_ id: String) {
        guard let index = entities.firstIndex(where: { $0.id == id }) else { return }
        let gone = entities.remove(at: index)
        mentioned.append(EntityRef(name: gone.name, entityType: gone.entityType))
    }
}
