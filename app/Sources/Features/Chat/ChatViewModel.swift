import Client
import Foundation
import Observation
import UI

/// A chat: its messages, the reply streaming in, the composer, the model picker, and the approvals the model asks for.
@Observable @MainActor
public final class ChatViewModel {
    public let client: any BackendClient
    /// Whether the backend can be reached; an iPhone's Mac may be away.
    private let canAsk: @MainActor () -> Bool
    /// What is asked may leave for whoever answers it; when it may not yet, this asks and says no.
    var maySend: @MainActor () -> Bool = { true }
    public private(set) var sessionId: String? {
        didSet { picker.chatId = sessionId }
    }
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

    /// The question being written, what it names in it.
    public var draft = TokenText()
    /// What "@" and "/" offer for the word being typed.
    let picker: ReferencePickerViewModel
    /// The skills turned on, for a card that names one.
    private var skills: [Skill] = []
    /// What the next question is about beside its words: Ask's page, a meeting just imported.
    public private(set) var attached: [ShownReference] = []
    /// The documents, by app path, the next question sends whole instead of looked up.
    private var wholeFiles: Set<String> = []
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
    /// Questions sent and not saved yet, by turn: Try Again sends the same again.
    private var unsaved: [String: Unsaved] = [:]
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
    /// The chosen voice failed: a Mac voice reads the rest of that reply.
    public private(set) var hasChangedVoice = false
    /// What Read Aloud is saying now in the reply being read: its sentence, and its word when the voice times words.
    public private(set) var spoken: SpokenHighlight?
    /// The marks reached since the lit sentence began.
    private var reachedMarks: [SpeechMark] = []
    private var speechRequest: UInt64 = 0

    /// Called when a new chat gets its id, so the window can show it as that chat.
    public var onCreated: ((String) -> Void)?

    /// The turn of the reply under way: only its own stream may end it.
    private var replyTurn: String?
    /// The spoken reply on screen, by its message's id: it shows what was heard, and nothing more, until it is over.
    private var spokenReply: String?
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

    #if os(macOS)
        static let hints = [
            String(localized: "Ask anything, @ to use something"), String(localized: "Ask about your meetings…"),
            String(localized: "Press ⌘L to jump here"),
        ]
    #else
        /// Short: two buttons stand beside it.
        static let hints = [String(localized: "Ask anything")]
    #endif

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
        client: any BackendClient, sessionId: String? = nil, context: ChatContext? = nil, models: Models? = nil,
        canAsk: @escaping @MainActor () -> Bool = { true }
    ) {
        self.client = client
        self.canAsk = canAsk
        composer = ComposerViewModel(client: client)
        picker = ReferencePickerViewModel(client: client)
        artifacts = ArtifactViewModel(client: client)
        self.sessionId = sessionId
        self.context = context
        placeholder = context?.placeholder ?? Self.hints.randomElement() ?? ""
        attached = [context?.item].compactMap(\.self)
        picker.chatId = sessionId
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
        if let selectedIdentity { return selectedIdentity.name }
        return chatModel != nil && chatProvider == nil
            ? String(localized: "No Model") : String(localized: "Choose a Model")
    }

    public var canSend: Bool {
        !draft.trimmed.isEmpty && canAskNow
    }

    /// A question can go now: none is being answered, and the backend can be reached.
    var canAskNow: Bool { !isStreaming && canAsk() }

    /// The chat couldn't be read, as the computer it is on can't be reached.
    var isOutOfReach: Bool { sessionId != nil && turns.isEmpty && failure?.code == .computerUnreachable }

    /// The last reply's follow-up suggestions, while one can be asked.
    public var suggestions: [String] {
        guard canAskNow, let last = turns.last, !last.isUser else { return [] }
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

    /// Its result is on screen: it leaves New results once nothing in it waits.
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
        // On its own: it lasts as long as the reply, and goes on when the page is left.
        Task { await joinReply() }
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

    /// Where a voice conversation goes on: this chat, or a new one filed as its first message would be.
    var conversationInput: ConversationInput {
        let about = attached.first { $0 == context?.item }?.sent.reference
        return ConversationInput(sessionId: sessionId, meetingId: about?.kind == .meeting ? about?.id : nil)
    }

    public func send() {
        guard canSend, maySend() else { return }
        sendWithComposerContext(draft.trimmed)
        draft = TokenText()
    }

    /// Answers `failed`'s question again (the reply, or the question if none was kept): the last saved one in place.
    public func retry(_ failed: ChatTurn) {
        guard canAskNow, let index = turns.firstIndex(where: { $0.id == failed.id }),
            let asked = failed.isUser ? index : turns[..<index].lastIndex(where: \.isUser), maySend()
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
            if let kept = unsaved[question.id] {
                turns.removeSubrange(asked...)
                ask(question, with: kept.input, from: kept.composed)
            } else {
                ask(question.copied(), with: makeInput(from: question))
            }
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
        reply.model = nextModel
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
        guard canAskNow, maySend() else { return }
        sendWithComposerContext(TokenText(suggestion))
    }

    /// Sends `words` with what the composer holds, which then empties.
    private func sendWithComposerContext(_ words: TokenText) {
        let named = words.tokens.compactMap { token, place -> ShownReference? in
            guard var shown = ShownReference(token) else { return nil }
            shown.sent.range = TextRange(start: place.lowerBound, end: place.upperBound)
            return shown
        }
        let references = (attached + named).map { shown in
            var shown = shown
            shown.sent.sendWhole = isSentWhole(shown.sent.reference.id)
            return shown
        }
        var question = ChatTurn(id: "question-\(UUID().uuidString)", isUser: true, parts: [.text(words.plain)])
        if !references.isEmpty { question.parts.append(.references(references)) }
        question.parts += attachments.map {
            .file(AttachedFile(path: $0.path, filename: $0.filename, mediaType: $0.mediaType))
        }
        let files = attachments.map { file in
            var file = file
            file.sendWhole = isSentWhole(file.path)
            return file
        }
        let input = makeInput(from: question, attachments: files)
        let composed = Composed(words: words, attached: attached, attachments: attachments, wholeFiles: wholeFiles)
        (attached, attachments, wholeFiles) = ([], [], [])
        ask(question, with: input, from: composed)
    }

    /// Puts a question Rust refused back in the composer, to be changed and sent again, unless another is begun there.
    private func takeBack(_ turnId: String) {
        guard let composed = unsaved[turnId]?.composed, draft.isEmpty, attached.isEmpty, attachments.isEmpty else {
            return
        }
        turns.removeAll { $0.id == turnId }
        unsaved[turnId] = nil
        (draft, attached) = (composed.words, composed.attached)
        (attachments, wholeFiles) = (composed.attachments, composed.wholeFiles)
    }

    /// `question` as the backend takes it; `attachments`: its files when they aren't in the app yet.
    private func makeInput(from question: ChatTurn, attachments: [ChatAttachment]? = nil) -> ChatInput {
        let references = question.references.map(\.sent)
        // A new chat Ask opened on a meeting is filed under it, unless its chip was removed.
        let about = context?.item.sent.reference
        let isAboutMeeting = about?.kind == .meeting && references.contains { $0.reference == about }
        return ChatInput(
            text: question.text, meetingId: isAboutMeeting ? about?.id : nil,
            references: references, reasoningEffort: reasoningEffort,
            attachments: attachments
                ?? question.uploads.map {
                    ChatAttachment(path: $0.path, mediaType: $0.mediaType, filename: $0.filename)
                })
    }

    private func ask(_ question: ChatTurn, with input: ChatInput, from composed: Composed? = nil) {
        failure = nil
        turns.append(question)
        sentQuestion = question.id
        var input = input
        input.sessionId = sessionId
        unsaved[question.id] = Unsaved(input: input, composed: composed)
        let turnIds = (question: question.id, reply: startReplyTurn())
        let readsBack = !input.attachments.isEmpty || !input.references.isEmpty
        Task { [weak self] in
            await self?.stream(turnIds: turnIds, readsBack: readsBack) { [input] client in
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

    /// Where a file to send is: one from disk where it is, one already in the app in the app's files.
    func fileURL(of path: String) -> URL {
        path.hasPrefix("/") ? URL(filePath: path) : fileURL(path: path)
    }

    /// An app path (`assets/…`, a tool's image) as the file on disk.
    public func fileURL(path: String) -> URL {
        client.fileURL(path: path)
    }

    /// The recording a reply's card plays at `path`, with its words; nil when it can't be read.
    func readRecording(path: String) async -> GalleryItem? {
        try? await client.getGalleryItem(path: path)
    }

    /// Takes the artifact a reply's card shows at `path`, as the card appears; one a reply under way made is shown.
    public func loadArtifact(path: String) async {
        await artifacts.add(path: path, isNew: isStreaming)
    }

    #if os(macOS)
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
    #endif

    public func removeAttachment(_ attachment: ChatAttachment) {
        attachments.removeAll { $0 == attachment }
    }

    func detach(_ reference: ShownReference) {
        attached.removeAll { $0.id == reference.id }
    }

    /// Whether the document at `path` goes to the model whole instead of being looked up as needed.
    func isSentWhole(_ path: String) -> Bool { wholeFiles.contains(path) }

    func setSentWhole(_ path: String, _ whole: Bool) {
        if whole { wholeFiles.insert(path) } else { wholeFiles.remove(path) }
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
            attached += found.compactMap {
                if case .meeting(let meeting) = $0 {
                    ShownReference(.meeting, id: meeting.id, label: meeting.title)
                } else {
                    nil
                }
            }
        } catch let error as ClientError {
            failure = error
        } catch {
            failure = ClientError(code: .invalidInput, detail: error.localizedDescription)
        }
    }

    /// Adds dictated words to the draft, after a space unless it is empty or already ends in whitespace.
    public func appendDictation(_ text: String) {
        draft.append(words: text)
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
        turnIds: (question: String, reply: String), readsBack: Bool = false,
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
            unsaved[turnIds.question] = nil
            setMessageId(reply.replyId, of: turnIds.reply)
            if readsBack { await takeSavedQuestion(reply.questionId, of: turnIds.question) }
            for event in reply.written { await take(event, in: turnIds.reply) }
            // What was there before it was joined isn't paced as if it came now.
            if !reply.written.isEmpty { live?.showAll() }
            for try await event in reply.events { await take(event, in: turnIds.reply) }
            // Its end never came: what it showed stays until the saved reply is read.
            if turns.contains(where: { $0.id == turnIds.reply && $0.isStreaming }) { endUnsaved(turnIds.reply) }
        } catch let error as ClientError {
            endUnsaved(turnIds.reply)
            if error.code == .invalidInput { takeBack(turnIds.question) }
            if !error.isCancellation { failure = error }
        } catch is CancellationError {
            endUnsaved(turnIds.reply)
        } catch {
            endUnsaved(turnIds.reply)
            failure = ClientError(code: .internal, detail: String(describing: error))
        }
    }

    /// One event of the reply in turn `turnId`.
    private func take(_ event: ChatEvent, in turnId: String) async {
        switch event {
        case .finished(let message):
            live?.finish()
            await live?.waitUntilShown()
            if let index = turns.firstIndex(where: { $0.messageId == message.id }) {
                turns[index].suggestedAt = Date()
            }
            await settle(message)
            endReply(turnId)
        case .approvalNeeded(let request): askApproval(request)
        case .approvalWithdrawn(let callId): withdrawApproval(callId)
        case .stopped(let message):
            live?.showAll()
            await settle(message)
        case .failed(let error, let message):
            live?.showAll()
            if let message {
                await settle(message)
            } else {
                endUnsaved(turnId)
                if !error.isCancellation { failure = error }
            }
        default:
            live?.receive(event)
        }
    }

    // MARK: A reply asked for elsewhere

    /// No reply is under way here, typed or spoken.
    private var canJoin: Bool { !isStreaming && spokenReply == nil }

    /// Shows the reply another window or device asked for, if one is being written, from where it has got to.
    private func joinReply() async {
        guard canJoin, let sessionId, let reply = (try? await client.joinReply(sessionId: sessionId)) ?? nil else {
            return
        }
        if !turns.contains(where: { $0.messageId == reply.questionId }) { await load(sessionId) }
        guard canJoin, let asked = turns.lastIndex(where: { $0.messageId == reply.questionId }) else { return }
        // Asked again, it takes the place of the reply that failed or was stopped.
        turns.removeSubrange((asked + 1)...)
        let turnIds = (question: turns[asked].id, reply: startReplyTurn())
        await stream(turnIds: turnIds) { _ in reply }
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

    /// The question as saved: its files at their app paths (copied in), and what it names as it is now.
    private func takeSavedQuestion(_ messageId: String, of turnId: String) async {
        guard let sessionId,
            let latest = try? await client.getChatMessages(id: sessionId, beforeSeq: nil, limit: Paging.chatPageSize),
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

    // MARK: A voice conversation

    /// A spoken question is in the chat and its reply has begun: both join it as any others do.
    func takeSpoken(_ text: String, question: String, reply: String, in chat: String, voice: String) async {
        failure = nil
        endSpokenReply()
        if let index = turns.firstIndex(where: { $0.messageId == question }) {
            // It went on after a pause: the same question, longer, and its first answer gone.
            turns[index].parts = [.text(text)]
            turns.removeSubrange((index + 1)...)
        } else {
            turns.append(spokenTurn(question, isUser: true, text: text, voice: voice))
            sentQuestion = turns.last?.id
        }
        var answer = spokenTurn(reply, isUser: false, text: "", voice: voice)
        answer.isStreaming = true
        turns.append(answer)
        spokenReply = reply
        if sessionId == nil {
            sessionId = chat
            onCreated?(chat)
        }
        await load(chat)
    }

    /// What stands over the first turn of each voice conversation, by turn: how many questions, and how long it was.
    var voiceLabels: [String: String] {
        var labels: [String: String] = [:]
        for (id, spoken) in Dictionary(grouping: turns.filter { $0.voice != nil }, by: \.voice) where id != nil {
            guard let first = spoken.first, let last = spoken.last else { continue }
            let end = last.createdAt.addingTimeInterval(Double(last.durationMs ?? 0) / 1000)
            labels[first.id] = VoiceCopy.conversationLabel(
                questions: spoken.count(where: \.isUser), seconds: end.timeIntervalSince(first.createdAt))
        }
        return labels
    }

    /// "Now using GPT-4.1", by the turn it stands over: the question whose reply ran on another model than the one before.
    var modelChanges: [String: String] {
        var changes: [String: String] = [:]
        var last: ModelRef?
        var question: String?
        for turn in turns {
            if turn.isUser { question = turn.id }
            guard let writer = turn.model else { continue }
            if let last, last != writer {
                changes[question ?? turn.id] = ReplyWords.nowUsing(identity(of: writer).name)
            }
            (last, question) = (writer, nil)
        }
        return changes
    }

    private func spokenTurn(_ message: String, isUser: Bool, text: String, voice: String) -> ChatTurn {
        var turn = ChatTurn(id: "spoken-\(message)", isUser: isUser, parts: text.isEmpty ? [] : [.text(text)])
        turn.messageId = message
        turn.voice = voice
        if !isUser { turn.model = nextModel }
        return turn
    }

    /// Reply `message` is written: from here it waits on the voice, not on the model.
    func awaitVoice(of message: String) {
        guard message == spokenReply, let index = turns.firstIndex(where: { $0.messageId == message }) else { return }
        turns[index].voiceAwaitedAt = Date()
    }

    /// Reply `message` as far as it has been heard.
    func showHeard(_ text: String, of message: String) {
        guard message == spokenReply, let index = turns.firstIndex(where: { $0.messageId == message }) else { return }
        turns[index].parts = [.text(text)]
    }

    /// Roci has stopped speaking: the reply rests at what was heard, and takes its saved form once that says no more.
    func restSpokenReply(_ message: String) async {
        guard message == spokenReply, let index = turns.firstIndex(where: { $0.messageId == message && $0.isStreaming })
        else { return }
        turns[index].isStreaming = false
        if let sessionId { await load(sessionId) }
    }

    /// The conversation is over and saved: its messages take their places. `error`: why, when nobody ended it.
    func endSpoken(_ error: ClientError?) async {
        endSpokenReply()
        mcpApprovals.removeAll()
        // The computer may be gone with it: what is read then is older than what was said.
        if let sessionId { await load(sessionId, keepsSpoken: error?.code == .voiceEnded) }
        if let error, !error.isCancellation { failure = error }
    }

    private func endSpokenReply() {
        if let index = turns.firstIndex(where: { $0.messageId == spokenReply && $0.isStreaming }) {
            turns[index].isStreaming = false
        }
        spokenReply = nil
    }

    func askApproval(_ request: McpApprovalRequest) { mcpApprovals.append(request) }

    func withdrawApproval(_ callId: String) { mcpApprovals.removeAll { $0.callId == callId } }

    // MARK: Loading

    /// Loads the chat and its latest messages, as many as show (at least a page); shown turns keep their identity.
    /// `keepsSpoken`: what was said and isn't among them stays.
    func load(_ id: String, keepsSpoken: Bool = false) async {
        // The turns and the end of loading land in one update, so they fade in together.
        defer { isLoading = false }
        let wasUnread = turns.isEmpty
        do {
            let chat = try await client.getChat(id: id)
            let shown = max(turns.count(where: { $0.messageId != nil }), Paging.chatPageSize)
            let page = try await client.getChatMessages(id: id, beforeSeq: nil, limit: shown)
            title = chat.title
            chatModel = chat.model
            run = chat.run
            let loaded = makeTurns(page.messages)
            let saved = Set(loaded.compactMap(\.messageId))
            // Older pages read while this one was on its way stay above it, with their own (older) cursor.
            let older = Array(turns.prefix { $0.messageId.map { !saved.contains($0) } ?? false })
            // A question just sent and its reply under way aren't saved yet: they stay, after the saved ones.
            let pending = turns.dropFirst(older.count).filter { turn in
                !(turn.messageId.map(saved.contains) ?? false)
                    && (turn.messageId == nil || turn.isStreaming || turn.messageId == spokenReply
                        || keepsSpoken && turn.voice != nil)
            }
            turns = older + loaded + pending
            await follow(loaded.flatMap(\.files))
            if older.isEmpty { olderCursor = page.olderCursor }
            olderFailed = false
            // Only the failure to read it is over: a question that didn't go keeps its own.
            if wasUnread, failure?.isOutOfReach == true { failure = nil }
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

    /// The place in a document the passage link `key` in an answer opens; nil when it can't be found.
    func findPassage(_ key: String) async -> ReplySource? {
        guard let sessionId else { return nil }
        return try? await client.findPassage(chatId: sessionId, key: key)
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
        guard let page = try? await client.getChatMessages(id: sessionId, beforeSeq: before, limit: Paging.chatPageSize)
        else {
            olderFailed = true
            return
        }
        // A reload in the meantime read its own pages and cursor.
        guard olderCursor == before else { return }
        let shown = Set(turns.compactMap(\.messageId))
        turns = makeTurns(page.messages.filter { !shown.contains($0.id) }) + turns
        olderCursor = page.olderCursor
    }

    /// Saved messages as turns: one already on screen keeps its identity.
    private func makeTurns(_ messages: [ChatMessage]) -> [ChatTurn] {
        messages.map { message in
            guard var turn = turns.first(where: { $0.messageId == message.id }) else { return ChatTurn(message) }
            // A spoken reply never shows words nobody has heard.
            if message.id == spokenReply, message.text.count > turn.text.count { return turn }
            turn.apply(message)
            return turn
        }
    }

    // MARK: Models

    public func loadModels() async {
        if let read = try? await client.listModelChoices(.chat) { (modelChoices, hasReadModels) = (read, true) }
        defaultModel = (try? await client.getDefaultModels()).map(\.chatModel).flatMap { $0.isEmpty ? nil : $0 }
    }

    /// Picks the model: this chat's once it has answered (Rust keeps it to its provider's), else the one new chats start with.
    public func choose(model: ModelChoice) async {
        guard model.ready else { return }
        if let chatModel, let sessionId {
            self.chatModel = model.ref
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
            return choices.first { $0.ref == chatModel }
        }
        return choices.first { $0.value == defaultModel }
    }

    /// The model a reply starting now runs on.
    private var nextModel: ModelRef? { chatModel ?? selectedChoice?.ref }

    /// The name of the model the chat runs on; nil until the chat is read, or when there is none.
    var modelName: String? { isLoading ? nil : selectedIdentity?.name }

    /// The model menu's selection.
    public var selectedModel: String? { selectedChoice?.value }

    /// The logo and name of the model the next reply runs on, as the menu shows it; nil when there is none.
    public var selectedIdentity: ModelIdentity? {
        if let selectedChoice { return identity(of: selectedChoice) }
        guard let chatModel, !hasReadModels else { return nil }
        return identity(of: chatModel)
    }

    /// The logo and name of the model that wrote `turn`, as the model menu shows them.
    public func replyModel(of turn: ChatTurn) -> ModelIdentity {
        turn.model.map(identity(of:)) ?? selectedIdentity
            ?? ModelIdentity(logo: BrandLogo.generic, name: "", provider: "")
    }

    /// A model by its provider and id: as its choice shows it, or by its ids when it is no longer offered.
    private func identity(of model: ModelRef) -> ModelIdentity {
        let choice = modelChoices.groups.flatMap(\.choices).first { $0.ref == model }
        return choice.map(identity(of:))
            ?? ModelIdentity(logo: BrandLogo.provider(model.provider), name: model.model, provider: model.provider)
    }

    private func identity(of choice: ModelChoice) -> ModelIdentity {
        let providerTitle = modelChoices.groups.first { $0.provider == choice.provider }?.title ?? choice.provider
        return ModelIdentity(
            logo: BrandLogo.model(logo: choice.logo, maker: choice.maker), name: choice.label, provider: providerTitle)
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
        hasChangedVoice = false
        spoken = nil
        reachedMarks = []
        let text = turn.text
        Task { [weak self] in
            do {
                try await self?.client.speakReply(requestId: request, text: text)
                // The page may have been left, its events with it: the reading is over all the same.
                if let self, self.speechRequest == request { self.endSpeech() }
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
        hasChangedVoice = false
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
        case .replyStarted(let id) where id == sessionId:
            Task { await joinReply() }
        case .runChanged(let id, _):
            if let sessionId, id == run?.id, !isStreaming {
                Task { await load(sessionId) }
            }
            Task { await readTriedRun(id) }
        case .speechChunkStarted(let request, _, _) where request == speechRequest:
            preparingSpeech = false
        case .speechMarkStarted(let request, _, let mark) where request == speechRequest:
            reach(mark)
        case .speechVoiceChanged(let request) where request == speechRequest:
            // After Stop, or in a chat that isn't reading, there is nothing to say it of.
            hasChangedVoice = readingAloud != nil
        case .speechFinished(let request) where request == speechRequest:
            endSpeech()
        case .sourceIndexed(ownerKind: "file", let id, let state):
            guard let path = followedFiles[id] else { break }
            fileStates[path] = SourceState(rawValue: state)
            fileProgress.finish(path)
        case .sourceProgressed(ownerKind: "file", let id, let done, let total):
            if let path = followedFiles[id] { fileProgress.update(path, done: done, total: total) }
        case .lagged:
            if !isStreaming { Task { await prepare() } }
        default:
            break
        }
    }
}

/// A model as the chat names it: its logo tile, its name and its provider's.
public struct ModelIdentity: Hashable, Sendable {
    public let logo: String
    public let name: String
    public let provider: String

    /// "Provider · Model", or the one name the two share.
    public var title: String { provider == name ? name : provider + MenuOption.factSeparator + name }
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

/// What the composer held when a question was sent.
private struct Composed {
    let words: TokenText
    let attached: [ShownReference]
    let attachments: [ChatAttachment]
    let wholeFiles: Set<String>
}

/// A question that isn't saved yet: as the backend takes it, and as it was written.
private struct Unsaved {
    let input: ChatInput
    let composed: Composed?
}
