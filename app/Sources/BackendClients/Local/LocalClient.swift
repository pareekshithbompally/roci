#if os(macOS)
    import Bindings
    import Client
    import Foundation

    /// `BackendClient` over the Rust backend, in this process.
    public final class LocalClient: BackendClient {
        private let backend: Backend
        private let caps: Capabilities
        /// Nil without a network to be found on (a test's backend).
        private let pairing: PairingDesk?

        private init(backend: Backend, pairing: PairingDesk?) {
            self.backend = backend
            self.pairing = pairing
            self.caps = Capabilities(backend.capabilities())
        }

        /// Starts the backend: once per app run, then `shutdown()` before quitting. Logs go to `<logs>/app.log`.
        @concurrent public static func start(config: BackendSetup, platform: PlatformServices) async throws
            -> LocalClient
        {
            try ClientError.mapping { try startLogging(logs: config.logs, fileName: "app.log") }
            let backend = try await ClientError.mapping {
                try await Backend.start(
                    config: config.bindings,
                    appleOnDevice: platform.onDeviceModel.map { OnDeviceModelAdapter($0) },
                    appleSpeech: platform.speechRecognizer.map { SpeechRecognizerAdapter($0) },
                    duplexAudio: platform.duplexAudio.map { DuplexAudioAdapter($0) },
                    documentReader: platform.pdfReader.map { PDFTextReaderAdapter($0) },
                    calendar: platform.calendar.map { CalendarStoreAdapter($0) },
                    notes: platform.notes.map { NotesStoreAdapter($0) },
                    notifier: platform.notices.map { NoticeCenterAdapter($0) }
                )
            }
            let pairing = platform.pairing.map {
                PairingDesk(backend: backend, network: $0, urlScheme: config.urlScheme)
            }
            Task { try? await pairing?.resume() }
            return LocalClient(backend: backend, pairing: pairing)
        }

        /// What the app binary does when a coding agent launches it with `mcp`.
        public static func runMcpRelay(appData: String, opener: any AppOpener) throws {
            try ClientError.mapping { try Bindings.runMcpRelay(appData: appData, launcher: AppOpenerAdapter(opener)) }
        }

        /// Runs a call that returns nothing off the caller's thread (`CallbackThread`).
        private func detached(_ call: @escaping @Sendable (Backend) -> Void) {
            let backend = backend
            Task.detached { call(backend) }
        }

        // MARK: Lifecycle

        public func capabilities() -> Capabilities { caps }

        public func events() -> AsyncStream<AppEvent> {
            let stream = backend.subscribeEvents()
            return AsyncStream { continuation in
                let task = Task {
                    while let event = await stream.next() {
                        continuation.yield(AppEvent(event))
                    }
                    continuation.finish()
                }
                continuation.onTermination = { _ in
                    task.cancel()
                    stream.cancel()
                }
            }
        }

        @discardableResult @concurrent public func shutdown() async -> Bool {
            await pairing?.close()
            return await backend.shutdown()
        }

        // MARK: Chat

        @concurrent public func streamChat(_ input: ChatInput) async throws -> ChatReply {
            Self.reply(try await ClientError.mapping { try await backend.streamChat(input: input.bindings) })
        }

        @concurrent public func retryReply(sessionId: String, reasoningEffort: ReasoningEffort) async throws
            -> ChatReply
        {
            Self.reply(
                try await ClientError.mapping {
                    try await backend.retryReply(sessionId: sessionId, reasoningEffort: reasoningEffort.bindings)
                })
        }

        @concurrent public func joinReply(sessionId: String) async throws -> ChatReply? {
            backend.joinReply(sessionId: sessionId).map { stream in
                Self.reply(stream) { [backend] in backend.stopReply(sessionId: sessionId) }
            }
        }

        /// Rust's reply stream as the app reads it: its ids, its events, and Stop. `stopJoined`: another window or device
        /// asked for it, so only Stop ends it, never leaving it.
        private static func reply(
            _ stream: Bindings.ChatStream, stopJoined: (@Sendable () -> Void)? = nil
        ) -> ChatReply {
            let events = AsyncThrowingStream<ChatEvent, any Error> { continuation in
                let task = Task {
                    while let event = await stream.next() {
                        // A finished reply's stream goes on for its suggestions; it ends when Rust closes it.
                        continuation.yield(ChatEvent(event))
                    }
                    continuation.finish()
                }
                continuation.onTermination = { termination in
                    task.cancel()
                    if case .cancelled = termination, stopJoined == nil { stream.cancel() }
                }
            }
            return ChatReply(
                sessionId: stream.sessionId(), questionId: stream.questionId(), replyId: stream.replyId(),
                written: stream.written().map(ChatEvent.init), events: events,
                stop: stopJoined ?? { stream.cancel() })
        }

        @concurrent public func answerProposal(
            messageId: String, callId: String, approved: Bool, edits: ProposalEdits
        ) async throws -> Proposal {
            try await ClientError.mapping {
                Proposal(
                    try await backend.answerProposal(
                        messageId: messageId, callId: callId, approved: approved, edits: edits.bindings))
            }
        }

        @concurrent public func undoProposal(messageId: String, callId: String) async throws -> Proposal {
            try await ClientError.mapping {
                Proposal(try await backend.undoProposal(messageId: messageId, callId: callId))
            }
        }

        // MARK: Sessions

        @concurrent public func listItems(before: ItemCursor?, limit: Int, filter: ItemFilter) async throws
            -> [SessionItem]
        {
            try await ClientError.mapping {
                try await backend.listItems(before: before?.bindings, limit: UInt32(limit), filter: filter.bindings)
                    .compactMap(SessionItem.init)
            }
        }

        @concurrent public func getItems(kind: ItemKind, ids: [String]) async throws -> [SessionItem] {
            try await ClientError.mapping {
                try await backend.getItems(kind: kind.bindings, ids: ids).compactMap(SessionItem.init)
            }
        }

        @concurrent public func countItems() async throws -> ItemCounts {
            try await ClientError.mapping { ItemCounts(try await backend.countItems()) }
        }

        @concurrent public func search(query: String, kinds: [SearchKind], cursor: String?, limit: Int) async throws
            -> SearchPage
        {
            try await ClientError.mapping {
                SearchPage(
                    try await backend.search(
                        query: query, kinds: kinds.map(\.bindings), cursor: cursor, limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func findReferences(words: String, group: ReferenceGroup?, chatId: String?, skip: Int)
            async throws -> ReferencePage
        {
            try await ClientError.mapping {
                ReferencePage(
                    try await backend.findReferences(
                        words: words, group: group?.bindings, chatId: chatId, skip: UInt32(clamping: skip)))
            }
        }

        @concurrent public func getChat(id: String) async throws -> Chat {
            try await ClientError.mapping { Chat(try await backend.getChat(id: id)) }
        }

        @concurrent public func setChatModel(id: String, model: String) async throws {
            try await ClientError.mapping { try await backend.setChatModel(id: id, model: model) }
        }

        @concurrent public func getChatMessages(id: String, beforeSeq: Int64?, limit: Int) async throws
            -> ChatMessagePage
        {
            try await ClientError.mapping {
                ChatMessagePage(
                    try await backend.getChatMessages(id: id, beforeSeq: beforeSeq, limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func findPassage(chatId: String, key: String) async throws -> ReplySource? {
            try await ClientError.mapping {
                try await backend.findPassage(chatId: chatId, key: key).map(ReplySource.init)
            }
        }

        @concurrent public func saveChat(_ input: ChatSaveInput) async throws {
            try await ClientError.mapping { try await backend.saveChat(input: input.bindings) }
        }

        @concurrent public func renameChat(id: String, title: String) async throws {
            try await ClientError.mapping { try await backend.renameChat(id: id, title: title) }
        }

        @concurrent public func deleteChat(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteChat(id: id) }
        }

        // MARK: Meetings

        @concurrent public func getMeeting(id: String) async throws -> MeetingDetail {
            try await ClientError.mapping { MeetingDetail(try await backend.getMeeting(id: id)) }
        }

        @concurrent public func getMeetingTurns(id: String, from: Int, limit: Int) async throws -> MeetingTurns {
            try await ClientError.mapping {
                MeetingTurns(
                    try await backend.getMeetingTurns(
                        id: id, from: UInt32(clamping: from), limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func listExistingMeetings(ids: [String]) async throws -> [String] {
            try await ClientError.mapping { try await backend.listExistingMeetings(ids: ids) }
        }

        /// Imports a meeting; a recording that isn't WAV is converted first (the backend copies it in before returning).
        @concurrent public func importMeeting(_ input: ImportInput) async throws -> String {
            var input = input
            let converted = try input.audioPath.map { URL(filePath: $0) }.flatMap(Self.convertedIfNeeded)
            defer { converted.map { try? FileManager.default.removeItem(at: $0) } }
            if let converted { input.audioPath = converted.path }
            return try await ClientError.mapping { try await backend.importMeeting(input: input.bindings) }
        }

        /// A temporary WAV of `source` when it isn't WAV already; audio AVFoundation can't read is invalid input.
        private static func convertedIfNeeded(_ source: URL) throws(ClientError) -> URL? {
            guard !WAVConverter.isWAV(source) else { return nil }
            do {
                return try WAVConverter.convertToTemporaryWAV(source)
            } catch {
                throw ClientError(code: .invalidInput, detail: String(localized: "This audio can’t be read."))
            }
        }

        @concurrent public func renameMeeting(id: String, title: String) async throws {
            try await ClientError.mapping { try await backend.renameMeeting(id: id, title: title) }
        }

        @concurrent public func deleteMeeting(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteMeeting(id: id) }
        }

        @concurrent public func listCategories() async throws -> [Category] {
            try await ClientError.mapping { try await backend.listCategories().map(Category.init) }
        }

        @concurrent public func saveMeetingNotes(meetingId: String, text: String) async throws {
            try await ClientError.mapping {
                try await backend.saveMeetingNotes(meetingId: meetingId, text: text)
            }
        }

        @concurrent public func listTodos(
            query: String, show: TodoShow, meetingId: String?, limit: Int, offset: Int
        ) async throws -> TodoPage {
            try await ClientError.mapping {
                TodoPage(
                    try await backend.listTodos(
                        query: TodoQuery(text: query, show: show.bindings, meetingId: meetingId), limit: UInt32(limit),
                        offset: UInt32(offset)))
            }
        }

        @concurrent public func listMeetingTodos(meetingId: String) async throws -> [TodoItem] {
            try await ClientError.mapping {
                try await backend.listMeetingTodos(meetingId: meetingId).map(TodoItem.init)
            }
        }

        @concurrent public func saveTodo(_ input: TodoInput) async throws {
            try await ClientError.mapping { try await backend.saveTodo(input: input.bindings) }
        }

        @concurrent public func setTodoCompleted(id: String, completed: Bool) async throws {
            try await ClientError.mapping { try await backend.setTodoCompleted(id: id, completed: completed) }
        }

        @concurrent public func deleteTodo(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteTodo(id: id) }
        }

        @concurrent public func scheduleTodoReminder(todoId: String, fireAt: Date) async throws {
            try await ClientError.mapping {
                try await backend.scheduleTodoReminder(todoId: todoId, atMs: fireAt.unixMs)
            }
        }

        @concurrent public func removeTodoReminder(todoId: String) async throws {
            try await ClientError.mapping { try await backend.removeTodoReminder(todoId: todoId) }
        }

        @concurrent public func runMeeting(id: String) async throws -> StepOutcome {
            try await ClientError.mapping { StepOutcome(try await backend.runMeeting(id: id)) }
        }

        @concurrent public func redoMeeting(
            id: String, from first: MeetingStep, names: [String], choices: RunChoices
        ) async throws -> StepOutcome {
            try await ClientError.mapping {
                StepOutcome(
                    try await backend.redoMeeting(
                        id: id, first: first.bindings, names: names, choices: choices.bindings))
            }
        }

        @concurrent public func restoreMeetingVersion(id: String) async throws {
            try await ClientError.mapping { try await backend.restoreMeetingVersion(id: id) }
        }

        @concurrent public func countName(meetingId: String, heard: String, name: String) async throws -> Int {
            try await ClientError.mapping { Int(try await backend.countName(id: meetingId, heard: heard, name: name)) }
        }

        @concurrent public func correctName(
            meetingId: String, heard: String, name: String, remember: Bool
        ) async throws -> PersonalizationProblem? {
            try await ClientError.mapping {
                try await backend.correctName(id: meetingId, heard: heard, name: name, remember: remember)
                    .map(PersonalizationProblem.init)
            }
        }

        public func cancelMeeting(id: String) { detached { $0.cancelMeeting(id: id) } }

        // MARK: Recording

        @concurrent public func startRecording(_ input: RecordInput) async throws -> RecordingStart {
            try await ClientError.mapping { RecordingStart(try await backend.startRecording(input: input.bindings)) }
        }

        @concurrent public func stopRecording(saveForLater: Bool) async throws -> String? {
            try await ClientError.mapping { try await backend.stopRecording(saveForLater: saveForLater) }
        }

        @concurrent public func pauseRecording() async { await backend.pauseRecording() }

        @concurrent public func resumeRecording() async throws {
            try await ClientError.mapping { try await backend.resumeRecording() }
        }

        @concurrent public func getRecorderState() async throws -> RecorderState {
            try await ClientError.mapping { RecorderState(try await backend.getRecorderState()) }
        }

        @concurrent public func getLiveDraft() async -> LiveDraft { LiveDraft(backend.getLiveDraft()) }

        @concurrent public func getRecordingNotices(meetingId: String) async -> RecordingNotices {
            RecordingNotices(backend.getRecordingNotices(meetingId: meetingId))
        }

        public func answerRecordingCheck(keep: Bool) {
            backend.answerRecordingCheck(keep: keep)
        }

        @concurrent public func recoverMeetings() async throws -> [String] {
            try await ClientError.mapping { try await backend.recoverMeetings() }
        }

        @concurrent public func getPermissionState(_ kind: PermissionKind) async -> PermissionState {
            PermissionState(backend.getPermissionState(kind: kind.bindings))
        }

        @concurrent public func requestPermission(_ kind: PermissionKind) async -> PermissionState {
            PermissionState(await backend.requestPermission(kind: kind.bindings))
        }

        // MARK: Transcription

        @concurrent public func startDictation() async throws -> DictationStart {
            try await ClientError.mapping { DictationStart(try await backend.startDictation()) }
        }

        /// Called in place (it only signals the dictation), so a Stop and a Cancel arrive in the order they were made.
        public func stopDictation(id: String, intent: DictationIntent) {
            backend.stopDictation(id: id, intent: intent.bindings)
        }

        public func cancelDictation(id: String) { backend.cancelDictation(id: id) }

        @concurrent public func getDictationState() async -> DictationSnapshot? {
            backend.getDictationState().map(DictationSnapshot.init)
        }

        public func dictationLevels() -> AsyncStream<DictationLevels> { .reading(backend.subscribeDictationLevels()) }

        @concurrent public func startConversation(_ input: ConversationInput) async throws -> ConversationStart {
            try await ClientError.mapping {
                ConversationStart(try await backend.startConversation(input: input.bindings))
            }
        }

        @concurrent public func endConversation() async { await backend.endConversation() }

        @concurrent public func noteDictationUnpasted(id: String, text: String) async {
            await backend.noteDictationUnpasted(id: id, text: text)
        }

        @concurrent public func listDictations(cursor: String?, limit: Int) async throws -> DictationPage {
            try await ClientError.mapping {
                DictationPage(try await backend.listDictations(cursor: cursor, limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func deleteDictation(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteDictation(id: id) }
        }

        @concurrent public func listSpeechModels() async throws -> [SpeechModelOption] {
            try await ClientError.mapping { try await backend.listSpeechModels().map(SpeechModelOption.init) }
        }

        @concurrent public func getAppleSpeechStatus() async throws -> AppleSpeechStatus {
            try await ClientError.mapping { AppleSpeechStatus(try await backend.getAppleSpeechStatus()) }
        }

        @concurrent public func requestAppleSpeechAccess() async throws -> Bool {
            try await ClientError.mapping { try await backend.requestAppleSpeechAccess() }
        }

        @concurrent public func prepareAppleSpeech() async throws {
            try await ClientError.mapping { try await backend.prepareAppleSpeech() }
        }

        // MARK: Search

        @concurrent public func getIndexStats() async throws -> IndexStats {
            try await ClientError.mapping { IndexStats(try await backend.getIndexStats()) }
        }

        @concurrent public func listIndexStates(kind: ItemKind) async throws -> [SourceStatus] {
            try await ClientError.mapping {
                try await backend.listIndexStates(kind: kind.bindings).map(SourceStatus.init)
            }
        }

        @concurrent public func rebuildIndex(_ scope: IndexScope) async throws {
            try await ClientError.mapping { try await backend.rebuildIndex(scope: scope.bindings) }
        }

        // MARK: Knowledge and memories

        @concurrent public func findEntities(
            query: String, kind: String?, limit: Int
        ) async throws -> [Entity] {
            try await ClientError.mapping {
                try await backend.findEntities(query: query, kind: kind, limit: Int64(limit)).map(Entity.init)
            }
        }

        @concurrent public func listEntityCards(
            query: String, kind: String?, limit: Int
        ) async throws -> [EntityCard] {
            try await ClientError.mapping {
                try await backend.listEntityCards(query: query, kind: kind, limit: Int64(limit)).map(EntityCard.init)
            }
        }

        @concurrent public func getEntity(id: String) async throws -> EntityDetail? {
            try await ClientError.mapping { try await backend.getEntity(id: id).map(EntityDetail.init) }
        }

        @concurrent public func prepareMeeting(for event: CalendarEvent) async throws -> [PersonBrief] {
            try await ClientError.mapping {
                try await backend.prepareMeeting(event: event.bindings).map(PersonBrief.init)
            }
        }

        @concurrent public func getOverview() async throws -> Overview {
            try await ClientError.mapping {
                Overview(try await backend.getOverview())
            }
        }

        @concurrent public func getStartPage() async throws -> StartPage {
            try await ClientError.mapping {
                StartPage(try await backend.getStartPage())
            }
        }

        @concurrent public func getMeetingRelations(meetingId: String) async throws -> MeetingRelations {
            try await ClientError.mapping {
                MeetingRelations(try await backend.getMeetingRelations(meetingId: meetingId))
            }
        }

        @concurrent public func listHeardNames(query: String, limit: Int) async throws -> [HeardName] {
            try await ClientError.mapping {
                try await backend.listHeardNames(query: query, limit: UInt32(limit)).map(HeardName.init)
            }
        }

        @concurrent public func linkName(meetingId: String, heard: EntityRef, entity: String?) async throws {
            try await ClientError.mapping {
                _ = try await backend.linkName(meetingId: meetingId, heard: heard.bindings, entity: entity)
            }
        }

        @concurrent public func unlinkEntity(meetingId: String, entity: String) async throws {
            try await ClientError.mapping { try await backend.unlinkEntity(meetingId: meetingId, entity: entity) }
        }

        @concurrent public func attachEvent(meetingId: String, event: CalendarEvent?) async throws {
            try await ClientError.mapping {
                try await backend.attachEvent(meetingId: meetingId, event: event?.bindings)
            }
        }

        @concurrent public func removeEntity(id: String) async throws {
            try await ClientError.mapping { try await backend.removeEntity(id: id) }
        }

        @concurrent public func mergeEntities(keep: String, other: String) async throws {
            try await ClientError.mapping { try await backend.mergeEntities(keep: keep, other: other) }
        }

        @concurrent public func saveEntity(_ edit: EntityEdit) async throws -> SavedEntity {
            try await ClientError.mapping { try await SavedEntity(backend.saveEntity(edit: edit.bindings)) }
        }

        @concurrent public func getSelf() async throws -> Entity? {
            try await ClientError.mapping { try await backend.getSelf().map(Entity.init) }
        }

        @concurrent public func getSelfQuestion() async throws -> SelfQuestion? {
            try await ClientError.mapping {
                try await backend.getSelfQuestion(accountName: NSFullUserName()).map(SelfQuestion.init)
            }
        }

        @concurrent public func getTodoOwner(id: String) async throws -> Entity? {
            try await ClientError.mapping { try await backend.getTodoOwner(id: id).map(Entity.init) }
        }

        @concurrent public func setSelf(person: String) async throws {
            try await ClientError.mapping { try await backend.setSelf(person: person) }
        }

        @concurrent public func getKnowledgeGraph(focus: String?, limit: Int) async throws -> KnowledgeGraph {
            try await ClientError.mapping {
                KnowledgeGraph(try await backend.getKnowledgeGraph(focus: focus, limit: Int64(limit)))
            }
        }

        @concurrent public func getMemoryGraph() async throws -> MemoryGraph {
            try await ClientError.mapping { MemoryGraph(try await backend.getMemoryGraph()) }
        }

        @concurrent public func saveMemory(_ input: MemoryInput) async throws -> Memory {
            try await ClientError.mapping { Memory(try await backend.saveMemory(input: input.bindings)) }
        }

        @concurrent public func deleteMemory(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteMemory(id: id) }
        }

        @concurrent public func deleteAllMemories() async throws {
            try await ClientError.mapping { try await backend.deleteAllMemories() }
        }

        // MARK: Library

        @concurrent public func listGallery(kind: GalleryKind, tag: String?, before: ItemCursor?, limit: Int)
            async throws
            -> [GalleryItem]
        {
            try await ClientError.mapping {
                try await backend.listGallery(
                    kind: kind.bindings, tag: tag, before: before?.bindings, limit: UInt32(limit)
                )
                .map(GalleryItem.init)
            }
        }

        @concurrent public func countGallery(kind: GalleryKind, tag: String?) async throws -> Int {
            try await ClientError.mapping { Int(try await backend.countGallery(kind: kind.bindings, tag: tag)) }
        }

        @concurrent public func getGalleryItem(path: String) async throws -> GalleryItem? {
            try await ClientError.mapping { try await backend.getGalleryItem(path: path).map(GalleryItem.init) }
        }

        @concurrent public func listKnowledge(show: KnowledgeShow, before: ItemCursor?, limit: Int) async throws
            -> [KnowledgeFile]
        {
            try await ClientError.mapping {
                try await backend.listKnowledge(show: show.bindings, before: before?.bindings, limit: UInt32(limit))
                    .map(KnowledgeFile.init)
            }
        }

        @concurrent public func countKnowledge(show: KnowledgeShow) async throws -> Int {
            try await ClientError.mapping { Int(try await backend.countKnowledge(show: show.bindings)) }
        }

        @concurrent public func searchKnowledge(query: String, show: KnowledgeShow, cursor: String?, limit: Int)
            async throws -> KnowledgePage
        {
            try await ClientError.mapping {
                KnowledgePage(
                    try await backend.searchKnowledge(
                        query: query, show: show.bindings, cursor: cursor, limit: UInt32(limit)))
            }
        }

        @concurrent public func getKnowledgeFile(path: String) async throws -> KnowledgeFile? {
            try await ClientError.mapping { try await backend.getKnowledgeFile(path: path).map(KnowledgeFile.init) }
        }

        @concurrent public func hasAsset(path: String) async throws -> Bool {
            try await ClientError.mapping { try await backend.hasAsset(path: path) }
        }

        @concurrent public func findKeptFile(source: URL) async throws -> String? {
            try await ClientError.mapping { try await backend.findKeptFile(source: source.path) }
        }

        @concurrent public func keepAsset(path: String) async throws {
            try await ClientError.mapping { try await backend.keepAsset(path: path) }
        }

        @concurrent public func deleteAsset(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteAsset(id: id) }
        }

        @concurrent public func findArtifact(path: String) async throws -> Artifact? {
            try await ClientError.mapping { try await backend.findArtifact(path: path).map(Artifact.init) }
        }

        @concurrent public func getArtifact(id: String) async throws -> ArtifactDetail {
            try await ClientError.mapping { ArtifactDetail(try await backend.getArtifact(id: id)) }
        }

        @concurrent public func listChatArtifacts(chatId: String) async throws -> [Artifact] {
            try await ClientError.mapping { try await backend.listChatArtifacts(chatId: chatId).map(Artifact.init) }
        }

        @concurrent public func listArtifactTags() async throws -> [String] {
            try await ClientError.mapping { try await backend.listArtifactTags() }
        }

        @concurrent public func saveArtifact(id: String, basedOn: Int, content: String) async throws -> Artifact {
            try await ClientError.mapping {
                Artifact(try await backend.saveArtifact(id: id, basedOn: UInt32(basedOn), content: content))
            }
        }

        @concurrent public func restoreArtifact(id: String, basedOn: Int, version: Int) async throws -> Artifact {
            try await ClientError.mapping {
                Artifact(try await backend.restoreArtifact(id: id, basedOn: UInt32(basedOn), version: UInt32(version)))
            }
        }

        @concurrent public func setArtifactTitle(id: String, title: String) async throws {
            try await ClientError.mapping { try await backend.setArtifactTitle(id: id, title: title) }
        }

        @concurrent public func setArtifactTags(id: String, tags: [String]) async throws {
            try await ClientError.mapping { try await backend.setArtifactTags(id: id, tags: tags) }
        }

        @concurrent public func exportArtifact(id: String) async throws -> String {
            try await ClientError.mapping { try await backend.exportArtifact(id: id) }
        }

        @concurrent public func artifactRuntimeFile(name: String) async -> Data? {
            backend.getArtifactRuntimeFile(name: name)
        }

        @concurrent public func readPageWords(path: String, page: Int) async throws -> [PageWord] {
            try await ClientError.mapping {
                try await backend.readPageWords(path: path, page: UInt32(clamping: page)).map(PageWord.init)
            }
        }

        @concurrent public func getDocumentPages(path: String) async throws -> DocumentPages {
            try await ClientError.mapping { DocumentPages(try await backend.getDocumentPages(path: path)) }
        }

        @concurrent public func addToKnowledge(source: URL, mediaType: String, pictures: Bool) async throws -> String {
            try await ClientError.mapping {
                try await backend.addToKnowledge(
                    source: source.path, filename: source.lastPathComponent, mediaType: mediaType, pictures: pictures)
            }
        }

        @concurrent public func setFilePictures(path: String, on: Bool) async throws {
            try await ClientError.mapping { try await backend.setFilePictures(path: path, on: on) }
        }

        @concurrent public func saveToKnowledge(title: String, text: String) async throws -> String {
            try await ClientError.mapping { try await backend.saveToKnowledge(title: title, text: text) }
        }

        @concurrent public func saveKnowledgeText(path: String, text: String) async throws {
            try await ClientError.mapping { try await backend.saveKnowledgeText(path: path, text: text) }
        }

        @concurrent public func makeDraftPath(path: String) async throws -> URL {
            try await ClientError.mapping { URL(filePath: try await backend.makeDraftPath(path: path)) }
        }

        @concurrent public func commitMarkup(path: String) async throws {
            try await ClientError.mapping { try await backend.commitMarkup(path: path) }
        }

        @concurrent public func getMarkupStyle() async throws -> MarkupStyle {
            try await ClientError.mapping { MarkupStyle(try await backend.getMarkupStyle()) }
        }

        @concurrent public func saveMarkupStyle(_ style: MarkupStyle) async throws {
            try await ClientError.mapping { try await backend.saveMarkupStyle(style: .init(style)) }
        }

        /// Every kept file is here.
        public func bringFile(_ url: URL) async {}

        public func fileURL(path: String) -> URL {
            URL(filePath: backend.resolveFile(path: path))
        }

        // MARK: Local models, usage, voices

        @concurrent public func getActivity() async -> ActivityView { ActivityView(backend.getActivity()) }

        @concurrent public func clearFinishedActivity() async { backend.clearFinishedActivity() }

        @concurrent public func getMenuBarModel() async throws -> MenuBarModel {
            try await ClientError.mapping { try await MenuBarModel(backend.getMenuModel()) }
        }

        @concurrent public func recordNextMeeting(occurrence: String, join: Bool) async {
            backend.recordNextMeeting(occurrence: occurrence, join: join)
        }

        @concurrent public func listLocalModels() async throws -> [LocalModel] {
            try await ClientError.mapping { try await backend.listLocalModels().map(LocalModel.init) }
        }

        @concurrent public func startModelDownload(id: String) async throws {
            try ClientError.mapping { try backend.startModelDownload(id: id) }
        }

        @concurrent public func cancelModelDownload(id: String) async throws {
            try ClientError.mapping { try backend.cancelModelDownload(id: id) }
        }

        @concurrent public func deleteModel(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteModel(id: id) }
        }

        @concurrent public func getModelMemory(id: String, contextTokens: Int, kvType: KvType) async throws -> Int {
            try await ClientError.mapping {
                Int(
                    try await backend.getModelMemory(
                        id: id, contextTokens: UInt32(contextTokens), kvType: kvType.bindings))
            }
        }

        @concurrent public func getFreeSpace() async throws -> Int {
            try await ClientError.mapping { Int(try await backend.getFreeSpace()) }
        }

        @concurrent public func setModelDirectory(_ dir: String?) async throws -> Bool {
            try await ClientError.mapping { try await backend.setModelDirectory(dir: dir) }
        }

        @concurrent public func isEngineRestartPending() async -> Bool {
            await backend.isEngineRestartPending()
        }

        @concurrent public func restartEngine() async throws {
            try await ClientError.mapping { try await backend.restartEngine() }
        }

        @concurrent public func summarizeUsage(_ query: UsageQuery) async throws -> UsageSummary {
            try await ClientError.mapping { UsageSummary(try await backend.summarizeUsage(query: query.bindings)) }
        }

        @concurrent public func listSessionUsage(sessionId: String) async throws -> [SessionUsage] {
            try await ClientError.mapping {
                try await backend.listSessionUsage(sessionId: sessionId).map(SessionUsage.init)
            }
        }

        /// The user's first weekday (1 is Sunday … 7 is Saturday), which a week's report starts on.
        private var firstWeekday: UInt8 { UInt8(Calendar.current.firstWeekday) }

        @concurrent public func getUsageReport(
            period: UsagePeriod, offset: Int, split: UsageSplit
        ) async throws -> UsageReport {
            try await ClientError.mapping {
                UsageReport(
                    try await backend.getUsageReport(
                        period: period.bindings, offset: UInt32(max(0, offset)), split: split.bindings,
                        firstWeekday: firstWeekday))
            }
        }

        @concurrent public func getUsagePart(
            period: UsagePeriod, offset: Int, split: UsageSplit, key: String
        ) async throws -> UsagePartPage {
            try await ClientError.mapping {
                UsagePartPage(
                    try await backend.getUsagePart(
                        period: period.bindings, offset: UInt32(max(0, offset)), split: split.bindings, key: key,
                        firstWeekday: firstWeekday))
            }
        }

        @concurrent public func listUsageTools(period: UsagePeriod, offset: Int) async throws -> [ToolUsage] {
            try await ClientError.mapping {
                try await backend.listUsageTools(
                    period: period.bindings, offset: UInt32(max(0, offset)), firstWeekday: firstWeekday
                ).map(ToolUsage.init)
            }
        }

        public func checkModelPrice(inputPer1m: Double?, outputPer1m: Double?, perMinute: Double?) -> PriceProblem? {
            Bindings.checkModelPrice(inputPer1m: inputPer1m, outputPer1m: outputPer1m, perMinute: perMinute)
                .map(PriceProblem.init)
        }

        @concurrent public func listModelPrices() async throws -> [PriceRow] {
            try await ClientError.mapping { try await backend.listModelPrices().map(PriceRow.init) }
        }

        @concurrent public func listVoices(engine: ReadAloudEngine) async throws -> VoiceList {
            try await ClientError.mapping { try await VoiceList(backend.listVoices(engine: engine.bindings)) }
        }

        @concurrent public func refreshVoices(engine: ReadAloudEngine) async throws {
            try await ClientError.mapping { try await backend.refreshVoices(engine: engine.bindings) }
        }

        @concurrent public func speakReply(requestId: UInt64, text: String) async throws {
            try await ClientError.mapping { try await backend.speakReply(requestId: requestId, text: text) }
        }

        @concurrent public func speakSample(engine: ReadAloudEngine, voice: String?) async throws {
            try await ClientError.mapping { try await backend.speakSample(engine: engine.bindings, voice: voice) }
        }

        @concurrent public func saveSpeech(text: String) async throws -> String {
            try await ClientError.mapping { try await backend.saveSpeech(text: text) }
        }

        public func stopSpeech() { detached { $0.stopSpeech() } }

        // MARK: Providers

        @concurrent public func listProviderSettings(scan: ProviderScan) async throws -> ProviderSettings {
            try await ClientError.mapping {
                ProviderSettings(try await backend.listProviderSettings(scan: scan.bindings))
            }
        }

        @concurrent public func updateProviders(_ change: ProviderChange) async throws {
            try await ClientError.mapping { try await backend.updateProviders(change: change.bindings) }
        }

        @concurrent public func testProvider(_ provider: String) async throws -> ConnectionCheck {
            try await ClientError.mapping { ConnectionCheck(try await backend.testProvider(provider: provider)) }
        }

        @concurrent public func deleteProvider(_ provider: String) async throws {
            try await ClientError.mapping { try await backend.deleteProvider(provider: provider) }
        }

        @concurrent public func listProviderModels(_ provider: String) async throws -> [ProviderModel] {
            try await ClientError.mapping {
                try await backend.listProviderModels(provider: provider).map(ProviderModel.init)
            }
        }

        @concurrent public func addLocalServer(address: String) async throws -> AddServerOutcome {
            try await ClientError.mapping {
                AddServerOutcome(try await backend.addLocalServer(address: address))
            }
        }

        @concurrent public func listModelChoices(_ job: ModelJob) async throws -> ModelChoices {
            try await ClientError.mapping { ModelChoices(try await backend.listModelChoices(job: job.bindings)) }
        }

        @concurrent public func getEngineSettings() async throws -> EngineSettings {
            try await ClientError.mapping { EngineSettings(try await backend.getEngineSettings()) }
        }

        @concurrent public func updateEngine(_ change: EngineChange) async throws {
            try await ClientError.mapping { try await backend.updateEngine(change: change.bindings) }
        }

        @concurrent public func getAppleIntelligenceStatus() async -> OnDeviceAvailability {
            OnDeviceAvailability(backend.getAppleIntelligenceStatus())
        }

        // MARK: Skills

        @concurrent public func listSkills() async throws -> [Skill] {
            try await ClientError.mapping { try await backend.listSkills().map(Skill.init) }
        }

        @concurrent public func saveSkill(_ draft: SkillDraft) async throws -> SkillProblem? {
            try await ClientError.mapping { try await backend.saveSkill(draft: draft.bindings).map(SkillProblem.init) }
        }

        @concurrent public func setSkillEnabled(id: String, enabled: Bool) async throws {
            try await ClientError.mapping { try await backend.setSkillEnabled(id: id, enabled: enabled) }
        }

        @concurrent public func deleteSkill(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteSkill(id: id) }
        }

        @concurrent public func duplicateSkill(id: String) async throws -> SkillProblem? {
            try await ClientError.mapping { try await backend.duplicateSkill(id: id).map(SkillProblem.init) }
        }

        @concurrent public func readSkillFile(path: String) async throws -> SkillFile? {
            try await ClientError.mapping { try await backend.readSkillFile(path: path).map(SkillFile.init) }
        }

        @concurrent public func exportSkill(id: String) async throws -> SkillExport {
            try await ClientError.mapping { SkillExport(try await backend.exportSkill(id: id)) }
        }

        // MARK: Routines

        @concurrent public func listRoutines(show: RoutinesShow, after: String?, limit: Int) async throws -> RoutinePage
        {
            try await ClientError.mapping {
                RoutinePage(
                    try await backend.listRoutines(show: show.bindings, after: after, limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func searchRoutines(
            query: String, show: RoutinesShow, after: String?, limit: Int
        ) async throws -> RoutinePage {
            try await ClientError.mapping {
                RoutinePage(
                    try await backend.searchRoutines(
                        query: query, show: show.bindings, after: after, limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func countRoutines(show: RoutinesShow) async throws -> Int {
            try await ClientError.mapping { Int(try await backend.countRoutines(show: show.bindings)) }
        }

        @concurrent public func getNextRoutineRun() async throws -> NextRoutineRun? {
            try await ClientError.mapping { try await backend.getNextRoutineRun().map(NextRoutineRun.init) }
        }

        @concurrent public func getRoutine(id: String) async throws -> Routine {
            try await ClientError.mapping { Routine(try await backend.getRoutine(id: id)) }
        }

        @concurrent public func saveRoutine(_ draft: RoutineDraft) async throws -> String {
            try await ClientError.mapping { try await backend.saveRoutine(draft: draft.bindings) }
        }

        @concurrent public func setRoutineEnabled(id: String, enabled: Bool) async throws {
            try await ClientError.mapping { try await backend.setRoutineEnabled(id: id, enabled: enabled) }
        }

        @concurrent public func countRoutineContents(id: String) async throws -> RoutineContents {
            try await ClientError.mapping { RoutineContents(try await backend.countRoutineContents(id: id)) }
        }

        @concurrent public func deleteRoutine(id: String) async throws {
            try await ClientError.mapping { try await backend.deleteRoutine(id: id) }
        }

        @concurrent public func runRoutine(id: String) async throws -> String {
            try await ClientError.mapping { try await backend.runRoutine(id: id) }
        }

        @concurrent public func tryRoutine(messageId: String, callId: String) async throws -> String {
            try await ClientError.mapping { try await backend.tryRoutine(messageId: messageId, callId: callId) }
        }

        @concurrent public func listRuns(routineId: String, before: ItemCursor?, limit: Int) async throws -> RunPage {
            try await ClientError.mapping {
                RunPage(
                    try await backend.listRuns(
                        routine: routineId, cursor: before?.bindings, limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func getRun(id: String) async throws -> RoutineRun {
            try await ClientError.mapping { RoutineRun(try await backend.getRun(id: id)) }
        }

        @concurrent public func stopRun(id: String) async throws {
            try await ClientError.mapping { try await backend.stopRun(id: id) }
        }

        @concurrent public func retryRun(id: String) async throws {
            try await ClientError.mapping { try await backend.retryRun(id: id) }
        }

        @concurrent public func markRunSeen(id: String) async throws {
            try await ClientError.mapping { try await backend.markRunSeen(id: id) }
        }

        @concurrent public func listRoutineTools() async throws -> RoutineTools {
            try await ClientError.mapping { RoutineTools(try await backend.listRoutineTools()) }
        }

        @concurrent public func getRoutineSettings() async throws -> RoutineSettings {
            try await ClientError.mapping { RoutineSettings(try await backend.getRoutineSettings()) }
        }

        @concurrent public func updateRoutineSettings(_ change: RoutineSettingsChange) async throws {
            try await ClientError.mapping { try await backend.updateRoutineSettings(change: change.bindings) }
        }

        // MARK: Personalization

        @concurrent public func getPersonalization() async throws -> Personalization {
            try await ClientError.mapping { Personalization(try await backend.getPersonalization()) }
        }

        @concurrent public func updatePersonalization(_ change: PersonalizationChange) async throws
            -> PersonalizationProblem?
        {
            try await ClientError.mapping {
                try await backend.updatePersonalization(change: change.bindings).map(PersonalizationProblem.init)
            }
        }

        @concurrent public func getModelTuning() async throws -> ModelTuningSettings {
            try await ClientError.mapping { ModelTuningSettings(try await backend.getModelTuning()) }
        }

        @concurrent public func getSystemPromptPreview() async throws -> String {
            try await ClientError.mapping { try await backend.getSystemPromptPreview() }
        }

        @concurrent public func getMcpSettings() async throws -> McpSettings {
            try await ClientError.mapping { McpSettings(try await backend.getMcpSettings()) }
        }

        @concurrent public func updateMcp(_ change: McpChange) async throws -> McpUpdate {
            try await ClientError.mapping { McpUpdate(try await backend.updateMcp(change: change.bindings)) }
        }

        @concurrent public func getMcpServerJson(_ name: String) async throws -> String {
            try await ClientError.mapping { try await backend.getMcpServerJson(name: name) }
        }

        @concurrent public func getMcpConfigJson() async throws -> String {
            try await ClientError.mapping { try await backend.getMcpConfigJson() }
        }

        @concurrent public func saveMcpServersJson(_ text: String, replacing: String?) async throws -> McpJsonOutcome {
            try await ClientError.mapping {
                McpJsonOutcome(try await backend.saveMcpServersJson(text: text, replacing: replacing))
            }
        }

        @concurrent public func saveMcpConfigJson(_ text: String) async throws -> McpJsonOutcome {
            try await ClientError.mapping { McpJsonOutcome(try await backend.saveMcpConfigJson(text: text)) }
        }

        @concurrent public func listMcpServers() async -> [McpServer] {
            await backend.listMcpServers().map(McpServer.init)
        }

        @concurrent public func listMcpTools() async -> [McpTool] { await backend.listMcpTools().map(McpTool.init) }

        @concurrent public func getChatTools(chatId: String?) async throws -> ChatToolsMenu {
            try await ClientError.mapping { ChatToolsMenu(try await backend.getChatTools(chatId: chatId)) }
        }

        @concurrent public func getAttachOptions(chatId: String?) async throws -> AttachOptions {
            try await ClientError.mapping { AttachOptions(try await backend.getAttachOptions(chatId: chatId)) }
        }

        @concurrent public func getChatUsage(chatId: String) async throws -> ChatUsage? {
            try await ClientError.mapping { try await backend.getChatUsage(chatId: chatId).map(ChatUsage.init) }
        }

        public func cancelMcpToolCall(cancellationToken: String) {
            detached { $0.cancelMcpToolCall(cancellationToken: cancellationToken) }
        }

        @concurrent public func answerMcpApproval(callId: String, decision: McpDecision) async throws {
            try ClientError.mapping { try backend.answerMcpApproval(callId: callId, decision: decision.bindings) }
        }

        @concurrent public func noteNetworkRestored() async { await backend.noteNetworkRestored() }

        @concurrent public func getMcpHostStatus() async -> McpHostStatus { McpHostStatus(backend.getMcpHostStatus()) }

        @concurrent public func listCodingAgents() async throws -> [CodingAgent] {
            try await ClientError.mapping { try await backend.listCodingAgents().map(CodingAgent.init) }
        }

        @concurrent public func registerCodingAgent(_ agent: CodingAgentKind, replaceExisting: Bool) async throws
            -> RegistrationReport
        {
            try await ClientError.mapping {
                RegistrationReport(
                    try await backend.registerCodingAgent(agent: agent.bindings, replaceExisting: replaceExisting))
            }
        }

        @concurrent public func unregisterCodingAgent(_ agent: CodingAgentKind) async throws -> RegistrationReport {
            try await ClientError.mapping {
                RegistrationReport(try await backend.unregisterCodingAgent(agent: agent.bindings))
            }
        }

        // MARK: Settings, system

        @concurrent public func getGeneral() async throws -> GeneralSettings {
            try await ClientError.mapping { GeneralSettings(try await backend.getGeneral()) }
        }

        @concurrent public func updateGeneral(_ change: GeneralChange) async throws {
            try await ClientError.mapping { try await backend.updateGeneral(change: change.bindings) }
        }

        @concurrent public func getDefaultModels() async throws -> DefaultModels {
            try await ClientError.mapping { DefaultModels(try await backend.getDefaultModels()) }
        }

        @concurrent public func updateDefaultModels(_ change: DefaultModelsChange) async throws {
            try await ClientError.mapping { try await backend.updateDefaultModels(change: change.bindings) }
        }

        @concurrent public func listDefaultSets() async throws -> [DefaultSetRow] {
            try await ClientError.mapping { try await backend.listDefaultSets().map(DefaultSetRow.init) }
        }

        @concurrent public func reviewDefaultSet(provider: String, set: OnDeviceSet?) async throws -> DefaultSetReview {
            try await ClientError.mapping {
                DefaultSetReview(try await backend.reviewDefaultSet(provider: provider, set: set?.bindings))
            }
        }

        @concurrent public func applyDefaultSet(provider: String, set: OnDeviceSet?, choices: [JobChoice]) async throws
        {
            try await ClientError.mapping {
                try await backend.applyDefaultSet(
                    provider: provider, set: set?.bindings, choices: choices.map(\.bindings))
            }
        }

        @concurrent public func getModelDirectory() async throws -> String? {
            try await ClientError.mapping { try await backend.getModelDirectory() }
        }

        @concurrent public func getNotifications() async throws -> NotificationSettings {
            try await ClientError.mapping { NotificationSettings(try await backend.getNotifications()) }
        }

        @concurrent public func updateNotifications(_ change: NotificationsChange) async throws {
            try await ClientError.mapping { try await backend.updateNotifications(change: change.bindings) }
        }

        @concurrent public func getIntegration(_ kind: IntegrationKind) async throws -> IntegrationSetting {
            try await ClientError.mapping { IntegrationSetting(try await backend.getIntegration(kind: kind.bindings)) }
        }

        @concurrent public func updateIntegration(_ kind: IntegrationKind, _ change: IntegrationChange) async throws {
            try await ClientError.mapping {
                try await backend.updateIntegration(kind: kind.bindings, change: change.bindings)
            }
        }

        @concurrent public func syncReminders(
            found: [FoundReminder], scheme: String, pullOnly: Bool
        ) async throws -> RemindersPlan? {
            try await ClientError.mapping {
                try await backend.syncReminders(found: found.map(\.bindings), scheme: scheme, pullOnly: pullOnly)
                    .map(RemindersPlan.init)
            }
        }

        @concurrent public func confirmRemindersWritten(_ writes: [ReminderWrite]) async throws {
            try await ClientError.mapping {
                try await backend.confirmRemindersWritten(written: writes.map(\.bindings))
            }
        }

        @concurrent public func importRemindersSent(_ todoIds: [String]) async throws {
            try await ClientError.mapping { try await backend.importRemindersSent(todoIds: todoIds) }
        }

        @concurrent public func findInMeeting(id: String, query: String) async throws -> MeetingMatches {
            try await ClientError.mapping { MeetingMatches(try await backend.findInMeeting(id: id, query: query)) }
        }

        @concurrent public func exportMeeting(
            id: String, format: MeetingExport.Format, part: MeetingExport.Part
        ) async throws -> String {
            try await ClientError.mapping {
                try await backend.exportMeeting(
                    id: id, headings: NoteHeadings.standard.bindings, format: format.bindings, part: part.bindings)
            }
        }

        @concurrent public func showAppleNote(id: String) async throws {
            try await ClientError.mapping { try await backend.showAppleNote(id: id) }
        }

        @concurrent public func getStorageSettings() async throws -> StorageSettings {
            try await ClientError.mapping { StorageSettings(try await backend.getStorageSettings()) }
        }

        @concurrent public func updateStorage(_ change: StorageChange) async throws {
            try await ClientError.mapping { try await backend.updateStorage(change: change.bindings) }
        }

        @concurrent public func deleteAll(_ retentionClass: RetentionClass) async throws {
            try await ClientError.mapping { try await backend.deleteAll(class: retentionClass.bindings) }
        }

        @concurrent public func clearCache() async throws {
            try await ClientError.mapping { try await backend.clearCache() }
        }

        @concurrent public func refreshModelCatalog() async -> Bool { await backend.refreshModelCatalog() }

        @concurrent public func getNotificationStatus() async -> NotificationStatus {
            NotificationStatus(backend.getNotificationStatus())
        }

        @concurrent public func requestNotificationPermission() async throws -> NotificationStatus {
            try await ClientError.mapping { NotificationStatus(try await backend.requestNotificationPermission()) }
        }

        public func answerNotification(_ response: NotificationResponse) {
            let response = response.bindings
            detached { $0.answerNotification(response: response) }
        }

        @concurrent public func listUpcoming(start: Date, end: Date) async throws -> UpcomingWeek {
            try await ClientError.mapping {
                UpcomingWeek(try await backend.listUpcoming(startAt: start.unixMs, endAt: end.unixMs))
            }
        }

        public func reportCalendarChanged() { detached { $0.reportCalendarChanged() } }

        public func snoozeCalendarCall(keys: [String], until: Date) {
            let untilMs = until.unixMs
            detached { $0.snoozeCalendarCall(keys: keys, untilMs: untilMs) }
        }

        public func listUrlActionLinks(scheme: String) -> [UrlActionLink] { UrlActionLink.list(scheme: scheme) }

        @concurrent public func getHexStatus() async throws -> HexStatus {
            try await ClientError.mapping { HexStatus(try await backend.getHexStatus()) }
        }

        @concurrent public func getHexSync() async -> HexSyncState {
            HexSyncState(backend.getHexSync())
        }

        @concurrent public func syncHex() async throws -> HexSyncState {
            try await ClientError.mapping { HexSyncState(try await backend.syncHex()) }
        }

        @concurrent public func noteAppActive() async {
            try? await backend.noteAppActive()
        }

        // MARK: Paired devices

        @concurrent public func listPairedDevices() async throws -> [PairedDevice] {
            try await ClientError.mapping { try await backend.listPairedDevices().map(PairedDevice.init) }
        }

        public func connectedDevices() -> AsyncStream<Set<String>> {
            pairing?.connectedDevices() ?? AsyncStream { $0.finish() }
        }

        @concurrent public func makePairingInvite() async throws -> PairingInvite {
            let desk = try pairingDesk()
            return try await ClientError.mapping { PairingInvite(try await desk.makeInvite()) }
        }

        @concurrent public func cancelPairingInvite() async { await pairing?.cancelInvite() }

        @concurrent public func removePairedDevice(id: String) async throws {
            let desk = try pairingDesk()
            try await ClientError.mapping { try await desk.remove(id: id) }
        }

        @concurrent public func getKeepsAwake() async throws -> Bool {
            try await ClientError.mapping { try await backend.getKeepAwake() }
        }

        @concurrent public func setKeepsAwake(_ on: Bool) async throws {
            try await ClientError.mapping { try await backend.setKeepAwake(on: on) }
        }

        private func pairingDesk() throws(ClientError) -> PairingDesk {
            guard let pairing else { throw ClientError(code: .unavailable, detail: "no network for pairing") }
            return pairing
        }
    }
#endif
