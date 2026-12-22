import Client
import Foundation
import Observation
import UI

/// A chat: its messages, the reply streaming in, the composer, the model picker, and the approvals the model asks for.
@Observable @MainActor
public final class ChatViewModel {
    public let client: any BackendClient
    public private(set) var sessionId: String?
    public private(set) var title = ""
    public private(set) var turns: [ChatTurn] = []
    /// The artifacts this chat's replies show: their cards, the pane and the page read from it.
    public let artifacts: ArtifactViewModel
    public private(set) var isLoading = false
    /// A page of older messages is being read, above the ones shown.
    public private(set) var isLoadingOlder = false
    /// An older page failed: none is asked for again until Try Again or a reload, so a failing read never repeats.
    public private(set) var olderFailed = false
    /// The `seq` older messages are read before; nil when the first message is shown.
    private var olderCursor: Int64?
    public private(set) var isStreaming = false
    /// The reply failed: shown under the conversation with its recovery.
    public private(set) var failure: ClientError?

    public var draft = "" {
        didSet {
            guard draft != oldValue else { return }
            completionTask?.cancel()
            completionTask = Task { await refreshCompletions() }
        }
    }
    /// What the line being typed asks for: meetings and Knowledge files after "@", saved prompts after a leading "/".
    public private(set) var completionGroups: [ResultGroup<Completion>] = []
    /// Where the completions stand; nil while none are open.
    public private(set) var completionPhase: ListPhase?
    /// The highlighted completion, moved with ↑ and ↓.
    public var completionSelection: Completion.ID?
    /// Esc closed the completions: they stay closed until the "@" or "/" being typed ends.
    @ObservationIgnored private var completionsDismissed = false
    /// The search for the completions, replaced by each change to the draft so an older answer never lands last.
    @ObservationIgnored private var completionTask: Task<Void, Never>?
    /// The skills turned on, for "/".
    private var skills: [Skill] = []
    /// Meetings, people and projects to send with the next question.
    public var mentions: [ChatMention] = []
    /// Files to send with the next question.
    public var attachments: [ChatAttachment] = []
    /// Documents picked, waiting on the add sheet.
    public var pendingAttach: PendingFiles?
    /// Each sent document's index state by its app path (one not reached yet is pending); its chip shows it.
    public private(set) var fileStates: [String: SourceState] = [:]
    /// How far each sent document being read has come, by its app path.
    public private(set) var fileProgress = IndexProgress()
    /// The documents followed: their id to their app path, for the index's events.
    private var followedFiles: [String: String] = [:]
    public var reasoningEffort: ReasoningEffort = .providerDefault
    public private(set) var modelChoices = ModelChoices(groups: [])
    /// The chat model setting: what a new chat runs on.
    private var defaultModel: String?
    /// The choices were read, so a model missing from them is gone.
    private var hasReadModels = false
    /// The routine's run whose result this chat is; nil for the user's own chats.
    public private(set) var run: RoutineRun?
    /// The run Try It started, by its proposal's `stepKey(turn:step:)`.
    public private(set) var triedRuns: [String: RoutineRun] = [:]
    /// The question sent last from this view: the conversation puts it at the top once, its reply writing below.
    public private(set) var sentQuestion: String?
    /// The model this chat keeps, from Rust (`Chat.model`); nil until a reply has gone through.
    public private(set) var chatModel: ModelRef?
    /// Where the answer to each proposal answered here is, by `stepKey(turn:step:)`.
    public private(set) var proposalAnswers: [String: ProposalAnswer] = [:]
    /// MCP tool calls waiting for permission, oldest first.
    public private(set) var mcpApprovals: [McpApprovalRequest] = []
    /// The streaming reply's tool calls waiting for permission, by `ToolCall.name`.
    public var toolsAwaitingApproval: Set<String> { Set(mcpApprovals.map(\.offeredAs)) }

    /// The work sections the user opened (thinking, tool calls, runs), by `stepKey(turn:step:)`.
    public var openThoughts: Set<String> = []
    /// The landing page's greeting, picked once per chat.
    public let greeting = ChatViewModel.greetings.randomElement() ?? ""
    /// The composer's hint, picked once per chat.
    public let placeholder: String
    /// What this chat is about, when Ask opened it: attached to its first message, and it starts with no landing.
    public let context: ChatContext?

    /// The reply being read aloud, and whether its voice is still getting ready.
    public private(set) var readingAloud: String?
    public private(set) var preparingSpeech = false
    /// What Read Aloud is saying now in the reply being read: its sentence, and its word when the voice times words.
    public private(set) var spoken: SpokenHighlight?
    /// The marks reached since the lit sentence began.
    private var reachedMarks: [SpeechMark] = []
    private var speechRequest: UInt64 = 0

    /// Called when a new chat gets its id, so the window can show it as that chat.
    public var onCreated: ((String) -> Void)?

    /// The turn of the reply under way: only its own stream may end it.
    private var replyTurn: String?
    /// The reply being streamed, to stop it; and whether Stop came before its stream opened.
    private var activeReply: ChatReply?
    private var stopRequested = false
    private var listening: Task<Void, Never>?
    /// The reply streaming in, as shown (only its view reads it).
    private(set) var live: LiveReply?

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

    /// The key of a step of a reply (a work section, a tool call): its turn’s identity on screen and the step.
    public static func stepKey(turn: String, step: String) -> String { "\(turn):\(step)" }

    /// What the composer shows about this chat's next reply: the Tools menu and the context ring.
    public let composer: ComposerViewModel
    /// Where the conversation was left.
    let place = PagePlace(holdsRows: true)
    /// The sent question's height as last shown, so the room under it is right from the first frame.
    @ObservationIgnored var sentQuestionHeight: CGFloat = 0

    /// The model menu as read: a new chat starts from the last chat's.
    public struct Models {
        let choices: ModelChoices
        let defaultModel: String?
    }
    var models: Models? {
        modelChoices.groups.isEmpty ? nil : Models(choices: modelChoices, defaultModel: defaultModel)
    }

    public init(
        client: any BackendClient, sessionId: String? = nil, context: ChatContext? = nil, models: Models? = nil
    ) {
        self.client = client
        composer = ComposerViewModel(client: client)
        artifacts = ArtifactViewModel(client: client)
        self.sessionId = sessionId
        self.context = context
        placeholder = context?.placeholder ?? Self.hints.randomElement() ?? ""
        switch context {
        case .mention(let mention): mentions = [mention]
        case .file(let file): attachments = [file]
        case nil: break
        }
        // A saved chat is loading from its first frame: it never shows as the landing page.
        isLoading = sessionId != nil
        if let models { (modelChoices, defaultModel, hasReadModels) = (models.choices, models.defaultModel, true) }
    }

    /// The provider an answered chat stays with, and the menu's words for it.
    public var onlyProvider: (provider: String, reason: String)? {
        guard let chatModel else { return nil }
        guard let group = chatProvider else {
            return (
                chatModel.provider,
                hasReadModels
                    ? String(localized: "This chat’s provider was removed. Start a new chat to use another.") : ""
            )
        }
        return (chatModel.provider, String(localized: "This chat stays with \(group.title)"))
    }

    /// The chat's provider, while it has a model ready.
    private var chatProvider: ModelChoiceGroup? {
        modelChoices.groups.first { $0.provider == chatModel?.provider && !$0.choices.isEmpty }
    }

    /// What the model button says: its model; with none, what to do about it.
    public var modelTitle: String {
        if let selectedChoice { return selectedChoice.label }
        guard let chatModel else { return String(localized: "Choose a Model") }
        guard hasReadModels else { return chatModel.model }
        return chatProvider == nil ? String(localized: "No Model") : String(localized: "Choose a Model")
    }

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
        await prepare()
        await loadSkills()
    }

    // MARK: A routine's run

    /// The user wrote here: the run is over, and the chat is their own.
    var isRunReplied: Bool { turns.contains { $0.isUser && !$0.isRunTask } }

    /// Its result is on screen: it leaves New Results once nothing in it waits.
    func noteRunSeen() async {
        guard let run, !run.seen, !run.status.isLive else { return }
        try? await client.markRunSeen(id: run.id)
    }

    func stopRun() async {
        guard let run else { return }
        await attempt { try await client.stopRun(id: run.id) }
    }

    /// Runs the same run again, in this chat.
    func retryRun() async {
        guard let run else { return }
        await attempt { try await client.retryRun(id: run.id) }
    }

    /// Try It: saves the drafted routine turned off and runs it once.
    func tryRoutine(_ asked: WaitingProposal) async {
        guard let messageId = asked.turn.messageId else { return }
        await attempt {
            let id = try await client.tryRoutine(messageId: messageId, callId: asked.callId)
            triedRuns[asked.id] = try await client.getRun(id: id)
        }
    }

    private func readTriedRun(_ id: String) async {
        guard let key = triedRuns.first(where: { $0.value.id == id })?.key else { return }
        if let run = try? await client.getRun(id: id) { triedRuns[key] = run }
    }

    private func attempt(_ work: () async throws -> Void) async {
        do { try await work() } catch { failure = error as? ClientError }
    }

    /// A skill's words, for a card that names it.
    func skillText(id: String) -> SkillText? {
        skills.first { $0.id == id }.map { SkillText(name: $0.name, description: $0.description, body: $0.body) }
    }

    private func loadSkills() async {
        if let read = try? await client.listSkills() { skills = read.filter(\.enabled) }
    }

    /// Reads what the page shows, the messages and the menus side by side: for the shell before it shows.
    public func prepare() async {
        async let models: Void = loadModels()
        async let menus: Void = composer.load(chatId: sessionId)
        if let sessionId, !isStreaming { await load(sessionId) }
        _ = await (models, menus)
        await colorCode()
    }

    /// Colours the latest replies' code, so it opens coloured.
    private func colorCode() async {
        for turn in turns.suffix(Layout.preparedTurns) where !turn.isUser {
            for segment in turn.segments(showingTools: false) {
                if case .text(let text, _) = segment { await MarkdownView.prepare(text) }
            }
        }
    }

    public func stop() {
        listening?.cancel()
        listening = nil
        // The room under the question sent last was for watching its reply: opened again, the chat has its own height.
        if !isStreaming { sentQuestion = nil }
    }

    // MARK: Sending

    public func send() {
        guard canSend else { return }
        let text = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        draft = ""
        sendWithComposerContext(text)
    }

    /// Answers `failed`'s question again (the reply, or the question if none was kept): the last saved one in place.
    public func retry(_ failed: ChatTurn) {
        guard !isStreaming, let index = turns.firstIndex(where: { $0.id == failed.id }),
            let asked = failed.isUser ? index : turns[..<index].lastIndex(where: \.isUser)
        else { return }
        let question = turns[asked]
        // A run is asked by its routine, not from here.
        guard !question.isRunTask else {
            Task { await retryRun() }
            return
        }
        failure = nil
        guard let sessionId, question.messageId != nil, asked == turns.lastIndex(where: \.isUser) else {
            // Never saved (it failed before reaching the chat): it goes again as itself, not as a second copy.
            if question.messageId == nil { turns.removeSubrange(asked...) }
            send(question.text, mentions: question.mentions, attachments: [])
            return
        }
        turns.removeSubrange((asked + 1)...)
        let turnIds = (question: question.id, reply: startReplyTurn())
        let effort = reasoningEffort
        Task { [weak self] in
            await self?.stream(turnIds: turnIds) { client in
                try await client.retryReply(sessionId: sessionId, reasoningEffort: effort)
            }
        }
    }

    /// A new reply turn, streaming, at the end: the one the chat now waits on.
    private func startReplyTurn() -> String {
        var reply = ChatTurn(id: "reply-\(UUID().uuidString)", isUser: false, parts: [])
        reply.isStreaming = true
        turns.append(reply)
        isStreaming = true
        stopRequested = false
        live = LiveReply()
        replyTurn = reply.id
        return reply.id
    }

    /// Sends a follow-up suggestion as the next message.
    public func send(suggestion: String) {
        guard !isStreaming else { return }
        sendWithComposerContext(suggestion)
    }

    /// Sends `text` with the mentions and files the composer holds, which then empties.
    private func sendWithComposerContext(_ text: String) {
        let (mentions, attachments) = (self.mentions, self.attachments)
        self.mentions = []
        self.attachments = []
        send(text, mentions: mentions, attachments: attachments)
    }

    /// The meeting a new chat is filed under: the one Ask opened it on, unless its chip was removed.
    private func meetingId(among attached: [String]) -> String? {
        guard case .mention(let mention)? = context, let id = mention.meetingId else { return nil }
        return attached.contains(id) ? id : nil
    }

    private func send(_ text: String, mentions: [ChatMention], attachments: [ChatAttachment]) {
        failure = nil
        var question = ChatTurn(id: "question-\(UUID().uuidString)", isUser: true, parts: [.text(text)])
        question.mentions = mentions
        let (meetings, entities) = (mentions.compactMap(\.meetingId), mentions.compactMap(\.entityId))
        if !mentions.isEmpty { question.parts.append(.mentions(meetings: meetings, entities: entities)) }
        question.parts += attachments.map {
            .file(AttachedFile(path: $0.path, filename: $0.filename, mediaType: $0.mediaType))
        }
        turns.append(question)
        sentQuestion = question.id
        let input = ChatInput(
            sessionId: sessionId, text: text, meetingId: meetingId(among: meetings), mentionedMeetingIds: meetings,
            mentionedEntityIds: entities, reasoningEffort: reasoningEffort, attachments: attachments)
        let turnIds = (question: question.id, reply: startReplyTurn())
        Task { [weak self] in
            await self?.stream(turnIds: turnIds, savesFiles: !attachments.isEmpty) { client in
                try await client.streamChat(input)
            }
        }
    }

    /// Adds files picked or dropped to the next message: the kinds and number Rust allows, saying what was left out.
    public func attach(_ urls: [URL]) {
        let options = composer.attach
        let fresh = urls.filter { url in !attachments.contains { $0.path == url.path } }
        let taken = fresh.filter { options?.accepts($0.lastPathComponent) ?? true }
        let room = max((options?.maxFiles ?? .max) - attachments.count, 0)
        let fitting = Array(taken.prefix(room))
        fitting.filter(\.isImage).forEach { add($0) }
        let documents = fitting.filter { !$0.isImage }
        if !documents.isEmpty {
            Task { pendingAttach = PendingFiles(documents, purpose: .chat, kept: await findKept(documents)) }
        }
        if taken.count < fresh.count {
            failure = ClientError(
                code: .invalidInput, detail: String(localized: "This model can’t read that kind of file."))
        } else if taken.count > room {
            failure = ClientError(
                code: .invalidInput,
                detail: String(localized: "A message takes at most \(options?.maxFiles ?? room) files."))
        }
    }

    /// Which of `urls` Knowledge already has, by content, with whether its copy's pages are searched as pictures.
    private func findKept(_ urls: [URL]) async -> [URL: Bool] {
        var kept: [URL: Bool] = [:]
        for url in urls {
            guard let path = try? await client.findKeptFile(source: url) else { continue }
            kept[url] = (try? await client.getKnowledgeFile(path: path))?.pictures ?? false
        }
        return kept
    }

    /// The add sheet's answer for the documents waiting on it.
    public func confirmAttach(keep: Bool, pictures: Bool) {
        guard let pending = pendingAttach else { return }
        pendingAttach = nil
        pending.files.forEach { add($0.url, keep: keep, pictures: pictures) }
    }

    private func add(_ url: URL, keep: Bool = false, pictures: Bool = false) {
        attachments.append(
            ChatAttachment(
                path: url.path, mediaType: url.mediaType, filename: url.lastPathComponent, keep: keep,
                pictures: pictures))
    }

    /// Where an attachment's file is: a file from disk where it is, a file already in the app (Ask's) in the app's files.
    public func fileURL(of attachment: ChatAttachment) -> URL {
        attachment.path.hasPrefix("/") ? URL(filePath: attachment.path) : fileURL(path: attachment.path)
    }

    /// An app path (`assets/…`, a tool's image) as the file on disk.
    public func fileURL(path: String) -> URL {
        client.fileURL(path: path)
    }

    /// Takes the artifact a reply's card shows at `path`, as the card appears; one a reply under way made is shown.
    public func loadArtifact(path: String) async {
        await artifacts.add(path: path, isNew: isStreaming)
    }

    /// A screenshot to attach, or why it couldn't be taken.
    func attachScreenshot(_ window: ScreenCapture.Window?) async {
        do {
            attach([try await ScreenCapture.capture(window)])
        } catch {
            failure = ClientError(
                code: .unavailable,
                detail: String(
                    localized:
                        "Couldn’t take the screenshot. Allow Roci in System Settings › Privacy & Security › Screen Recording."
                ))
        }
    }

    public func removeAttachment(_ attachment: ChatAttachment) {
        attachments.removeAll { $0 == attachment }
    }

    public func removeMention(_ mention: ChatMention) {
        mentions.removeAll { $0 == mention }
    }

    // MARK: Completions

    /// A meeting or Knowledge file to add to the message's context, or a skill to write in.
    public enum Completion: Hashable, Identifiable, Sendable {
        case meeting(Meeting)
        case file(KnowledgeFile)
        case skill(Skill)

        public var id: String {
            switch self {
            case .meeting(let meeting): "meeting:" + meeting.id
            case .file(let file): "file:" + file.path
            case .skill(let skill): "skill:" + skill.id
            }
        }
    }

    /// What the draft's last word asks to complete: the words after an "@", or after a leading "/".
    enum CompletionQuery: Equatable {
        case mention(String)
        case skill(String)

        var words: String {
            switch self {
            case .mention(let words), .skill(let words): words
            }
        }
    }

    /// The completions are up: open, past their first load, so no empty card shows while it reads.
    public var completionsShown: Bool {
        completionPhase != nil && completionPhase != .firstLoad
    }

    /// The completion Return takes, while there are any.
    public var selectedCompletion: Completion? {
        completionsShown ? ResultGroup.item(completionSelection, in: completionGroups) : nil
    }

    /// The newest meetings, and Knowledge files, an "@" offers.
    static let mentionLimit = 20

    /// Takes a completion: a meeting or file joins the context in place of its "@" words; a prompt becomes the draft.
    public func choose(_ completion: Completion) {
        switch completion {
        case .meeting(let meeting):
            dropMentionWord()
            if !mentions.contains(where: { $0.id == meeting.id }) { mentions.append(.meeting(meeting)) }
        case .file(let file):
            dropMentionWord()
            if !attachments.contains(where: { $0.path == file.path }) {
                attachments.append(ChatAttachment(path: file.path, mediaType: file.mediaType, filename: file.name))
            }
        case .skill(let skill):
            draft = skill.body
        }
        closeCompletions()
    }

    /// Esc: closes the completions until the "@" or "/" being typed ends.
    public func dismissCompletions() {
        completionsDismissed = true
        closeCompletions()
    }

    public func moveCompletion(by step: Int) {
        completionSelection = ResultGroup.move(completionSelection, by: step, in: completionGroups)
    }

    private func dropMentionWord() {
        if let at = Self.mentionStart(in: draft) { draft = String(draft[..<at]) }
    }

    private func closeCompletions() {
        completionPhase = nil
        completionGroups = []
        completionSelection = nil
    }

    /// Opens, refreshes or closes the completions for the draft; typed words wait out the search debounce.
    private func refreshCompletions() async {
        guard let query = completionQuery else {
            completionsDismissed = false
            return closeCompletions()
        }
        guard !completionsDismissed else { return }
        let opening = completionPhase == nil
        completionPhase = opening ? .firstLoad : .refreshing
        let groups: [ResultGroup<Completion>]
        switch query {
        case .mention(let words):
            if !opening { try? await Task.sleep(for: Motion.searchDebounce) }
            guard !Task.isCancelled else { return }
            groups = await mentionGroups(words)
        case .skill(let words):
            groups = skillGroups(words)
        }
        guard !Task.isCancelled else { return }
        completionGroups = groups
        completionPhase = groups.isEmpty ? (query.words.isEmpty ? .empty : .noMatch) : .loaded
        completionSelection = groups.first?.items.first?.id
    }

    /// The meetings, then the Knowledge files, matching `words`; the newest of each when there are none.
    private func mentionGroups(_ words: String) async -> [ResultGroup<Completion>] {
        async let meetings = mentionMeetings(words)
        async let files = mentionFiles(words)
        return await [
            ResultGroup(title: String(localized: "Meetings"), items: meetings),
            ResultGroup(title: String(localized: "Knowledge"), items: files),
        ].filter { !$0.items.isEmpty }
    }

    private func mentionMeetings(_ words: String) async -> [Completion] {
        let filter = ItemFilter(kind: .meeting, words: words.isEmpty ? nil : [words])
        let items = (try? await client.listItems(before: nil, limit: Self.mentionLimit, filter: filter)) ?? []
        return items.compactMap { if case .meeting(let meeting) = $0 { .meeting(meeting) } else { nil } }
    }

    private func mentionFiles(_ words: String) async -> [Completion] {
        guard !words.isEmpty else {
            let files = (try? await client.listKnowledge(show: .all, before: nil, limit: Self.mentionLimit)) ?? []
            return files.map(Completion.file)
        }
        let page = try? await client.searchKnowledge(
            query: words, show: .all, cursor: nil, limit: Self.mentionLimit)
        return (page?.hits ?? []).map { .file($0.file) }
    }

    private func skillGroups(_ words: String) -> [ResultGroup<Completion>] {
        let query = words.lowercased()
        let matching = skills.filter {
            query.isEmpty || $0.name.lowercased().contains(query) || $0.description.lowercased().contains(query)
        }
        let group = ResultGroup(title: SkillsCopy.title, items: matching.map(Completion.skill))
        return group.items.isEmpty ? [] : [group]
    }

    /// The draft's completion query; a leading "/" asks only while there are skills.
    private var completionQuery: CompletionQuery? {
        if let at = Self.mentionStart(in: draft) { return .mention(String(draft[draft.index(after: at)...])) }
        guard draft.hasPrefix("/"), !draft.contains("\n"), !skills.isEmpty else { return nil }
        return .skill(String(draft.dropFirst()))
    }

    /// Where the "@" word being typed starts: at the line's start or after a space, the draft ending in that one word.
    static func mentionStart(in text: String) -> String.Index? {
        guard let at = text.lastIndex(of: "@"), !text[at...].contains(where: \.isWhitespace) else { return nil }
        guard at == text.startIndex || text[text.index(before: at)].isWhitespace else { return nil }
        return at
    }

    /// Whether a document goes to the model whole instead of being looked up as needed.
    public func setSendWhole(_ attachment: ChatAttachment, _ whole: Bool) {
        guard let index = attachments.firstIndex(of: attachment) else { return }
        attachments[index].sendWhole = whole
    }

    /// Imports a recording or a transcript as a meeting, and adds it to the next message's context.
    public func importMeeting(_ url: URL, transcript: Bool) async {
        let title = url.deletingPathExtension().lastPathComponent
        do {
            let input =
                transcript
                ? ImportInput(title: title, transcript: try String(contentsOf: url, encoding: .utf8))
                : ImportInput(title: title, audioPath: url.path)
            let id = try await client.importMeeting(input)
            let found = try await client.getItems(kind: .meeting, ids: [id])
            mentions += found.compactMap { if case .meeting(let meeting) = $0 { .meeting(meeting) } else { nil } }
        } catch let error as ClientError {
            failure = error
        } catch {
            failure = ClientError(code: .invalidInput, detail: error.localizedDescription)
        }
    }

    /// Adds dictated words to the draft, after a space unless it is empty or already ends in whitespace.
    public func appendDictation(_ text: String) {
        let joined = draft.isEmpty || draft.last?.isWhitespace == true
        draft = joined ? draft + text : "\(draft) \(text)"
    }

    /// Stops the reply; what was written is kept, and the saved reply still arrives (`stopped`).
    public func stopReply() {
        stopRequested = true
        activeReply?.stop()
        // The model may be done already, its words still showing at the pace: Stop shows the rest now.
        live?.showAll()
    }

    /// Reads the reply `start` opens (a new question's, or a retried one's) into turn `turnIds.reply`.
    private func stream(
        turnIds: (question: String, reply: String), savesFiles: Bool = false,
        start: @Sendable (any BackendClient) async throws -> ChatReply
    ) async {
        defer { endReply(turnIds.reply) }
        do {
            let reply = try await start(client)
            activeReply = reply
            if stopRequested { reply.stop() }
            if sessionId == nil {
                sessionId = reply.sessionId
                onCreated?(reply.sessionId)
            }
            setMessageId(reply.questionId, of: turnIds.question)
            setMessageId(reply.replyId, of: turnIds.reply)
            if savesFiles { await takeSavedQuestion(reply.questionId, of: turnIds.question) }
            for try await event in reply.events {
                switch event {
                case .finished(let message):
                    live?.finish()
                    await live?.waitUntilShown()
                    if let index = turns.firstIndex(where: { $0.messageId == message.id }) {
                        turns[index].suggestedAt = Date()
                    }
                    await settle(message)
                    endReply(turnIds.reply)
                case .approvalNeeded(let request):
                    mcpApprovals.append(request)
                case .approvalWithdrawn(let callId):
                    mcpApprovals.removeAll { $0.callId == callId }
                case .stopped(let message):
                    live?.showAll()
                    await settle(message)
                case .failed(let error, let message):
                    live?.showAll()
                    if let message {
                        await settle(message)
                    } else {
                        endUnsaved(turnIds.reply)
                        if !error.isCancellation { failure = error }
                    }
                default:
                    live?.receive(event)
                }
            }
        } catch let error as ClientError {
            endUnsaved(turnIds.reply)
            if !error.isCancellation { failure = error }
        } catch is CancellationError {
            endUnsaved(turnIds.reply)
        } catch {
            endUnsaved(turnIds.reply)
            failure = ClientError(code: .internal, detail: String(describing: error))
        }
    }

    /// The reply in turn `turnId` is over: the chat stops streaming, unless another reply has started since.
    private func endReply(_ turnId: String) {
        if let index = turns.firstIndex(where: { $0.id == turnId }) { turns[index].isStreaming = false }
        guard replyTurn == turnId else { return }
        replyTurn = nil
        live = nil
        activeReply = nil
        isStreaming = false
        mcpApprovals.removeAll()
    }

    /// The question as saved: its files at their app paths (copied in), so its chips open what was kept.
    private func takeSavedQuestion(_ messageId: String, of turnId: String) async {
        guard let sessionId,
            let latest = try? await client.getChatMessages(id: sessionId, beforeSeq: nil, limit: Paging.pageSize),
            let saved = latest.messages.first(where: { $0.id == messageId }),
            let index = turns.firstIndex(where: { $0.id == turnId })
        else { return }
        turns[index].apply(saved)
        await follow(turns[index].files)
    }

    /// Reads where each saved document stands in the index; the index's events move it on from there.
    private func follow(_ files: [AttachedFile]) async {
        for file in files where file.isSaved && !file.isImage && fileStates[file.path] == nil {
            guard let found = try? await client.getKnowledgeFile(path: file.path) else { continue }
            followedFiles[found.id] = file.path
            fileStates[file.path] = found.state ?? .pending
        }
    }

    private func setMessageId(_ messageId: String, of turnId: String) {
        guard let index = turns.firstIndex(where: { $0.id == turnId }) else { return }
        turns[index].messageId = messageId
    }

    /// The saved message takes its turn's place; the chat's model (until known) and the composer are read back from Rust.
    private func settle(_ message: ChatMessage) async {
        if let index = turns.firstIndex(where: { $0.messageId == message.id }) { turns[index].apply(message) }
        if chatModel == nil, let sessionId, let chat = try? await client.getChat(id: sessionId) {
            chatModel = chat.model
        }
        await composer.load(chatId: sessionId)
    }

    /// A reply that ended before it was saved keeps what it showed; one that showed nothing goes.
    private func endUnsaved(_ turnId: String) {
        guard let index = turns.firstIndex(where: { $0.id == turnId }) else { return }
        let shown = live?.parts ?? []
        if shown.isEmpty { turns.remove(at: index) } else { turns[index].parts = shown }
    }

    /// Takes the title it was renamed to (the shell's Rename), as the backend sends no word of it.
    public func rename(to title: String) {
        self.title = title
    }

    // MARK: Loading

    /// Loads the chat and its latest messages, as many as show (at least a page); shown turns keep their identity.
    func load(_ id: String) async {
        // The turns and the end of loading land in one update, so they fade in together.
        defer { isLoading = false }
        do {
            let chat = try await client.getChat(id: id)
            let shown = max(turns.count(where: { $0.messageId != nil }), Paging.pageSize)
            let page = try await client.getChatMessages(id: id, beforeSeq: nil, limit: shown)
            title = chat.title
            chatModel = chat.model
            run = chat.run
            let loaded = await makeTurns(page.messages)
            let saved = Set(loaded.compactMap(\.messageId))
            // Older pages read while this one was on its way stay above it, with their own (older) cursor.
            let older = Array(turns.prefix { $0.messageId.map { !saved.contains($0) } ?? false })
            // A question just sent and its reply under way aren't saved yet: they stay, after the saved ones.
            let pending = turns.dropFirst(older.count).filter { turn in
                !(turn.messageId.map(saved.contains) ?? false) && (turn.messageId == nil || turn.isStreaming)
            }
            turns = older + loaded + pending
            await follow(loaded.flatMap(\.files))
            if older.isEmpty { olderCursor = page.olderCursor }
            olderFailed = false
            await artifacts.open(chatId: id)
        } catch let error as ClientError {
            if turns.isEmpty { failure = error }
        } catch {}
    }

    /// The paging the conversation follows upward: the page before the oldest message shown, once its top is near.
    public var olderPaging: Paging {
        Paging(hasMore: olderCursor != nil && !olderFailed, isLoading: isLoading || isLoadingOlder) { [weak self] in
            Task { await self?.loadOlder() }
        }
    }

    /// The failed older page, read again (the failure line's Try Again).
    public func retryOlder() async {
        olderFailed = false
        await loadOlder()
    }

    /// Reads the page of messages before the oldest shown and puts it above them; the view keeps its place.
    func loadOlder() async {
        guard let sessionId, let before = olderCursor, !isLoadingOlder else { return }
        isLoadingOlder = true
        defer { isLoadingOlder = false }
        guard let page = try? await client.getChatMessages(id: sessionId, beforeSeq: before, limit: Paging.pageSize)
        else {
            olderFailed = true
            return
        }
        // A reload in the meantime read its own pages and cursor.
        guard olderCursor == before else { return }
        let shown = Set(turns.compactMap(\.messageId))
        turns = await makeTurns(page.messages.filter { !shown.contains($0.id) }) + turns
        olderCursor = page.olderCursor
    }

    /// Saved messages as turns: one already on screen keeps its identity; what was attached to them is looked up.
    private func makeTurns(_ messages: [ChatMessage]) async -> [ChatTurn] {
        var made = messages.map { message in
            guard var turn = turns.first(where: { $0.messageId == message.id }) else { return ChatTurn(message) }
            turn.apply(message)
            return turn
        }
        let unresolved = made.filter(\.mentions.isEmpty)
        let found = await findMentions(
            meetings: Set(unresolved.flatMap(\.meetingIds)), entities: Set(unresolved.flatMap(\.entityIds)))
        for index in made.indices where made[index].mentions.isEmpty {
            let ids = made[index].meetingIds + made[index].entityIds
            made[index].mentions = ids.compactMap { id in found.first { $0.id == id } }
        }
        return made
    }

    /// The meetings, people and projects with these ids, as they are now; one gone is left out.
    private func findMentions(meetings: Set<String>, entities: Set<String>) async -> [ChatMention] {
        var found: [ChatMention] = []
        if !meetings.isEmpty {
            let items = (try? await client.getItems(kind: .meeting, ids: Array(meetings))) ?? []
            found += items.compactMap { if case .meeting(let meeting) = $0 { .meeting(meeting) } else { nil } }
        }
        for id in entities {
            if let entity = try? await client.getEntity(id: id)?.entity { found.append(.entity(entity)) }
        }
        return found
    }

    // MARK: Models

    public func loadModels() async {
        if let read = try? await client.listModelChoices(.chat) { (modelChoices, hasReadModels) = (read, true) }
        defaultModel = (try? await client.getDefaultModels()).map(\.chatModel).flatMap { $0.isEmpty ? nil : $0 }
    }

    /// Picks the model: this chat's once it has answered (its provider's only), else the one new chats start with.
    public func choose(model: ModelChoice) async {
        guard model.ready else { return }
        if let chatModel, let sessionId {
            guard model.provider == chatModel.provider else { return }
            self.chatModel = ModelRef(provider: model.provider, model: model.modelId)
            do {
                try await client.setChatModel(id: sessionId, model: model.value)
            } catch {
                self.chatModel = chatModel
                failure = error as? ClientError
            }
        } else {
            defaultModel = model.value
            try? await client.updateDefaultModels(.setChatModel(model.value))
        }
        await composer.load(chatId: sessionId)
    }

    /// Picks the chat model by its value (a menu's selection).
    public func choose(value: String) async {
        guard let choice = modelChoices.groups.flatMap(\.choices).first(where: { $0.value == value }) else { return }
        await choose(model: choice)
    }

    /// The model the next reply runs on: the chat's own once it has answered, else the chat model setting.
    public var selectedChoice: ModelChoice? {
        let choices = modelChoices.groups.flatMap(\.choices)
        if let chatModel {
            return choices.first { $0.provider == chatModel.provider && $0.modelId == chatModel.model }
        }
        return choices.first { $0.value == defaultModel }
    }

    /// The model menu's selection.
    public var selectedModel: String? { selectedChoice?.value }

    /// The logo and name of the model the next reply runs on, as the menu shows it; nil when there is none.
    public var selectedIdentity: ModelIdentity? {
        if let selectedChoice { return identity(of: selectedChoice) }
        guard let chatModel, !hasReadModels else { return nil }
        return identity(provider: chatModel.provider, model: chatModel.model)
    }

    /// The logo and name of the model that wrote `turn`, as the model menu shows them.
    public func replyModel(of turn: ChatTurn) -> ModelIdentity {
        guard let provider = turn.provider, let model = turn.model else {
            return selectedIdentity ?? ModelIdentity(logo: BrandLogo.generic, title: "", provider: "")
        }
        return identity(provider: provider, model: model)
    }

    /// A model by its provider and id: as its choice shows it, or by its ids when it is no longer offered.
    private func identity(provider: String, model: String) -> ModelIdentity {
        let choice = modelChoices.groups.flatMap(\.choices).first { $0.provider == provider && $0.modelId == model }
        return choice.map(identity(of:))
            ?? ModelIdentity(
                logo: BrandLogo.provider(provider),
                title: [provider, model].joined(separator: MenuOption.factSeparator), provider: provider)
    }

    private func identity(of choice: ModelChoice) -> ModelIdentity {
        let providerTitle = modelChoices.groups.first { $0.provider == choice.provider }?.title ?? choice.provider
        let title =
            providerTitle == choice.label ? choice.label : providerTitle + MenuOption.factSeparator + choice.label
        return ModelIdentity(
            logo: BrandLogo.model(logo: choice.logo, maker: choice.maker), title: title, provider: providerTitle)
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
        spoken = nil
        reachedMarks = []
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
        spoken = nil
        reachedMarks = []
    }

    /// A mark Read Aloud reached: a sentence starts a new run of marks, a word joins it; Rust gives each word's place.
    private func reach(_ mark: SpeechMark) {
        reachedMarks = mark.unit == .sentence ? [mark] : reachedMarks + [mark]
        spoken = .reached(reachedMarks)
    }

    // MARK: Approvals

    /// A change the latest reply proposed and nobody has answered: asked above the composer, then shown in the reply.
    public struct WaitingProposal: Identifiable {
        public let turn: ChatTurn
        public let callId: String
        public let proposal: Proposal
        /// Its place in `proposalAnswers`.
        public let id: String
    }

    public var waitingProposals: [WaitingProposal] {
        guard let turn = turns.last, !turn.isUser else { return [] }
        let parts = turn.isStreaming ? live?.parts ?? turn.parts : turn.parts
        return parts.compactMap { part in
            guard case .tool(let call) = part, let proposal = call.output?.meta?.proposal,
                isWaiting(proposal, callId: call.id, of: turn)
            else { return nil }
            return WaitingProposal(
                turn: turn, callId: call.id, proposal: proposal, id: Self.stepKey(turn: turn.id, step: call.id))
        }
    }

    /// Whether the composer is asking about this proposal, so the reply leaves it there.
    func isAskedAtComposer(_ proposal: Proposal, callId: String, of turn: ChatTurn) -> Bool {
        turn.id == turns.last?.id && isWaiting(proposal, callId: callId, of: turn)
    }

    private func isWaiting(_ proposal: Proposal, callId: String, of turn: ChatTurn) -> Bool {
        if case .settled = proposalAnswers[Self.stepKey(turn: turn.id, step: callId)] { return false }
        return proposal.decision == .proposed
    }

    /// Saves or declines what call `callId` of a reply proposed; its card says how it went, and can be tried again.
    public func answer(
        _ callId: String, of turn: ChatTurn, approved: Bool, edits: ProposalEdits = ProposalEdits()
    ) async {
        await settle(callId, of: turn) { client, messageId in
            try await client.answerProposal(messageId: messageId, callId: callId, approved: approved, edits: edits)
        }
    }

    /// Puts back the settings call `callId` changed.
    public func undo(_ callId: String, of turn: ChatTurn) async {
        await settle(callId, of: turn) { client, messageId in
            try await client.undoProposal(messageId: messageId, callId: callId)
        }
    }

    private func settle(
        _ callId: String, of turn: ChatTurn,
        _ save: @Sendable (any BackendClient, String) async throws -> Proposal
    ) async {
        guard let messageId = turn.messageId else { return }
        let key = Self.stepKey(turn: turn.id, step: callId)
        let before = proposalAnswers[key]
        proposalAnswers[key] = .saving
        do {
            let settled = try await save(client, messageId)
            proposalAnswers[key] = .settled(settled)
            // What it changed may be what this composer shows: the model, the tools.
            if settled.kind == .settings { await loadModels(); await composer.load(chatId: sessionId) }
        } catch {
            let reason = (error as? ClientError)?.detail
            if case .settled = before {
                proposalAnswers[key] = before
                failure = error as? ClientError
            } else {
                proposalAnswers[key] = .failed(reason)
            }
        }
    }

    /// Shows what went wrong beside the composer (a speech model's download).
    func show(failure sentence: String) {
        failure = ClientError(code: .internal, detail: sentence)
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
        artifacts.receive(event)
        switch event {
        case .skillsChanged:
            Task { await loadSkills() }
        case .chatSaved(let id) where id == sessionId && !isStreaming:
            Task { await load(id) }
        case .runChanged(let id, _):
            if let sessionId, id == run?.id, !isStreaming {
                Task { await load(sessionId) }
            }
            Task { await readTriedRun(id) }
        case .speechChunkStarted(let request, _, _) where request == speechRequest:
            preparingSpeech = false
        case .speechMarkStarted(let request, _, let mark) where request == speechRequest:
            reach(mark)
        case .speechFinished(let request) where request == speechRequest:
            endSpeech()
        case .sourceIndexed(ownerKind: "file", let id, let state):
            guard let path = followedFiles[id] else { break }
            fileStates[path] = SourceState(rawValue: state)
            fileProgress.finish(path)
        case .sourceProgressed(ownerKind: "file", let id, let done, let total):
            if let path = followedFiles[id] { fileProgress.update(path, done: done, total: total) }
        case .lagged:
            if let sessionId, !isStreaming { Task { await load(sessionId) } }
        default:
            break
        }
    }
}

/// The model that wrote a reply, as the chat names it: its logo tile, "Provider · Model", and its provider's name.
public struct ModelIdentity: Hashable, Sendable {
    public let logo: String
    public let title: String
    public let provider: String
}

/// Where the answer to a proposal is: going, kept (the proposal as it now is), or failed (its card asks again).
public enum ProposalAnswer: Hashable, Sendable {
    case saving
    case settled(Proposal)
    /// Why, when the backend said.
    case failed(String?)

    /// What its card says when it failed.
    var failure: String? {
        guard case .failed(let reason) = self else { return nil }
        return reason ?? String(localized: "Couldn’t save it. Nothing was changed.")
    }
}
