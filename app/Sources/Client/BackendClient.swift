import Foundation

/// What the features call: the backend's API in Swift's own terms; every throwing method throws `ClientError`.
public protocol BackendClient: AnyObject, Sendable {
    // MARK: Lifecycle

    func capabilities() -> Capabilities
    /// A new subscription to the backend's events; ends when the iterating task is cancelled.
    func events() -> AsyncStream<AppEvent>
    /// Before the app quits; false when the process must end without its teardown.
    @discardableResult func shutdown() async -> Bool

    // MARK: Chat

    func streamChat(_ input: ChatInput) async throws -> ChatReply
    /// Answers the chat's last question again in place: its failed or stopped reply is replaced, the question stays.
    func retryReply(sessionId: String, reasoningEffort: ReasoningEffort) async throws -> ChatReply
    /// The reply another window or device asked for in this chat, from where it has got to; nil when none is being written.
    func joinReply(sessionId: String) async throws -> ChatReply?
    /// Saves or declines what call `callId` of reply `messageId` proposed, with what was changed on its card.
    func answerProposal(messageId: String, callId: String, approved: Bool, edits: ProposalEdits) async throws
        -> Proposal
    /// Puts back the settings that call changed; returns the proposal as it now is.
    func undoProposal(messageId: String, callId: String) async throws -> Proposal

    // MARK: Sessions

    func listItems(before: ItemCursor?, limit: Int, filter: ItemFilter) async throws -> [SessionItem]
    func getItems(kind: ItemKind, ids: [String]) async throws -> [SessionItem]
    func countItems() async throws -> ItemCounts
    /// A page of meetings, chats and dictations of `kinds` (or all) matching every word of `query`, newest first.
    func search(query: String, kinds: [SearchKind], cursor: String?, limit: Int) async throws -> SearchPage
    /// What "@" offers for `words` in `group`, or in every group; `skip` rows of an open group were read before.
    func findReferences(words: String, group: ReferenceGroup?, chatId: String?, skip: Int) async throws
        -> ReferencePage
    /// A chat's header (title, model, waiting proposals), without its messages.
    func getChat(id: String) async throws -> Chat
    /// Picks the model a chat goes on with: any of its provider's, by its key (`provider::model`).
    func setChatModel(id: String, model: String) async throws
    /// Up to `limit` of a chat's messages before `beforeSeq` (the latest when nil), oldest first.
    func getChatMessages(id: String, beforeSeq: Int64?, limit: Int) async throws -> ChatMessagePage
    /// The place in a document a link in chat `chatId` opens, by its key; nil when nothing there cited it.
    func findPassage(chatId: String, key: String) async throws -> ReplySource?
    func saveChat(_ input: ChatSaveInput) async throws
    func renameChat(id: String, title: String) async throws
    func deleteChat(id: String) async throws

    // MARK: Meetings

    /// A meeting with its summary, notes and recordings, and its transcript's first turns and their count.
    func getMeeting(id: String) async throws -> MeetingDetail
    /// Turns `from..<from + limit` of a meeting's transcript, with how many it has.
    func getMeetingTurns(id: String, from: Int, limit: Int) async throws -> MeetingTurns
    func listExistingMeetings(ids: [String]) async throws -> [String]
    /// Creates a meeting from a WAV file or a transcript and starts its pipeline; returns its id.
    func importMeeting(_ input: ImportInput) async throws -> String
    func renameMeeting(id: String, title: String) async throws
    func deleteMeeting(id: String) async throws
    func listCategories() async throws -> [Category]
    /// Saves a meeting's notes, one Markdown document.
    func saveMeetingNotes(meetingId: String, text: String) async throws
    /// The To-dos list today: what `query` matches (every word) under `show`, in one meeting or all, by section, paged.
    func listTodos(query: String, show: TodoShow, meetingId: String?, limit: Int, offset: Int) async throws -> TodoPage
    func listMeetingTodos(meetingId: String) async throws -> [TodoItem]
    func saveTodo(_ input: TodoInput) async throws
    func setTodoCompleted(id: String, completed: Bool) async throws
    func deleteTodo(id: String) async throws
    /// Reminds of a to-do at `fireAt` (Settings › Notifications › To-do reminders).
    func scheduleTodoReminder(todoId: String, fireAt: Date) async throws
    /// Takes a to-do's reminder away: its notification and its row.
    func removeTodoReminder(todoId: String) async throws
    /// Runs a meeting on from Rust's next step (Transcribe, Summarize, Retry); the last step's outcome.
    func runMeeting(id: String) async throws -> StepOutcome
    /// Runs a meeting again from `first`, told `names` from now on; its text stays until the new one is saved.
    func redoMeeting(
        id: String, from first: MeetingStep, names: [String], choices: RunChoices
    ) async throws -> StepOutcome
    /// Swaps a meeting with the version its last redo replaced; again brings this one back.
    func restoreMeetingVersion(id: String) async throws
    /// How many times a meeting says `heard` where it should say `name`.
    func countName(meetingId: String, heard: String, name: String) async throws -> Int
    /// Writes `heard` as `name` everywhere a meeting says it; `remember` adds it to the vocabulary, or says why it can't.
    func correctName(
        meetingId: String, heard: String, name: String, remember: Bool
    ) async throws -> PersonalizationProblem?
    func cancelMeeting(id: String)

    // MARK: Recording

    func startRecording(_ input: RecordInput) async throws -> RecordingStart
    /// The meeting's id, or nil when nothing was recording.
    func stopRecording(saveForLater: Bool) async throws -> String?
    func pauseRecording() async
    func resumeRecording() async throws
    func getRecorderState() async throws -> RecorderState
    func getLiveDraft() async -> LiveDraft
    /// The recording's notices now (its dropped sources, the in-app question), for a page opened at any time.
    func getRecordingNotices(meetingId: String) async -> RecordingNotices
    /// Keep or Stop on the page's recording check: the same answer as the notification's buttons.
    func answerRecordingCheck(keep: Bool)
    func recoverMeetings() async throws -> [String]
    func getPermissionState(_ kind: PermissionKind) async -> PermissionState
    /// Asks for `kind` if it was never decided (macOS's own prompt) and waits for the answer; how it stands then.
    func requestPermission(_ kind: PermissionKind) async -> PermissionState

    // MARK: Transcription

    /// Starts a dictation: its id once it is `starting`, or the missing microphone permission.
    func startDictation() async throws -> DictationStart
    /// Stops dictation `id`'s recording: its words are finished, kept, and end it with `intent`. Nothing for another id.
    func stopDictation(id: String, intent: DictationIntent)
    /// Ends dictation `id` at once; nothing is kept. Nothing for another id.
    func cancelDictation(id: String)
    /// The dictation running now and where it is, nil when none runs: what a lagged event stream missed.
    func getDictationState() async -> DictationSnapshot?
    /// The running dictation's band levels, newest only; ends when the iterating task is cancelled.
    func dictationLevels() -> AsyncStream<DictationLevels>
    /// Opens a voice conversation, or says the microphone permission is missing.
    func startConversation(_ input: ConversationInput) async throws -> ConversationStart
    /// Ends the conversation that has this computer's microphone, a paired device's too, and waits until it is free.
    func endConversation() async
    /// A dictation made outside the app couldn't be pasted where it was spoken.
    func noteDictationUnpasted(id: String, text: String) async
    /// A page of `limit` dictations after `cursor` (a page's `next`), newest first.
    func listDictations(cursor: String?, limit: Int) async throws -> DictationPage
    func deleteDictation(id: String) async throws
    func listSpeechModels() async throws -> [SpeechModelOption]
    func getAppleSpeechStatus() async throws -> AppleSpeechStatus
    func requestAppleSpeechAccess() async throws -> Bool
    /// Downloads Apple's speech model for the user's language when it is missing.
    func prepareAppleSpeech() async throws

    // MARK: Search

    func getIndexStats() async throws -> IndexStats
    func listIndexStates(kind: ItemKind) async throws -> [SourceStatus]
    func rebuildIndex(_ scope: IndexScope) async throws

    // MARK: Knowledge and memories

    /// `kind`: person, organization or project only; nil for all.
    func findEntities(query: String, kind: String?, limit: Int) async throws -> [Entity]
    /// `findEntities`, each as its card.
    func listEntityCards(query: String, kind: String?, limit: Int) async throws -> [EntityCard]
    func getEntity(id: String) async throws -> EntityDetail?
    /// The known people `event` is with, and what is open between them and the user.
    func prepareMeeting(for event: CalendarEvent) async throws -> [PersonBrief]
    /// Who and what a meeting is linked to, the other names it heard, and the meetings that relate to it.
    func getMeetingRelations(meetingId: String) async throws -> MeetingRelations
    /// The Agenda's Overview: today and the week ahead.
    func getOverview() async throws -> Overview
    /// The new chat page's cards: what is worth doing now; none when the user hid them.
    func getStartPage() async throws -> StartPage
    /// The names meetings heard that are in no one's card, matching `query`.
    func listHeardNames(query: String, limit: Int) async throws -> [HeardName]
    /// Says who a name in one meeting is: `entity`, or a new card by that name when nil.
    func linkName(meetingId: String, heard: EntityRef, entity: String?) async throws
    /// Says the names a meeting links to `entity` are no one of the user's there.
    func unlinkEntity(meetingId: String, entity: String) async throws
    /// Links a meeting to a calendar event, whose guests are then its people; nil unlinks it.
    func attachEvent(meetingId: String, event: CalendarEvent?) async throws
    /// Saves a card, or says who else goes by one of its names.
    func saveEntity(_ edit: EntityEdit) async throws -> SavedEntity
    /// Takes an entity out of People with the memories about it; meetings keep its name.
    func removeEntity(id: String) async throws
    /// Makes `other` the same entity as `keep`; it can't be undone.
    func mergeEntities(keep: String, other: String) async throws
    /// The person the user said they are; nil until they say.
    func getSelf() async throws -> Entity?
    /// Who the user might be, to ask them; nil once they said, or while Roci knows no people.
    func getSelfQuestion() async throws -> SelfQuestion?
    /// Whose an open to-do is; nil when no one known goes by its owner's name.
    func getTodoOwner(id: String) async throws -> Entity?
    /// Says which person the user is.
    func setSelf(person: String) async throws
    func getKnowledgeGraph(focus: String?, limit: Int) async throws -> KnowledgeGraph
    func getMemoryGraph() async throws -> MemoryGraph
    func saveMemory(_ input: MemoryInput) async throws -> Memory
    func deleteMemory(id: String) async throws
    func deleteAllMemories() async throws

    // MARK: Skills

    /// Every skill, the user's own first; `skillsChanged` says when to read them again.
    func listSkills() async throws -> [Skill]
    /// One the rules refuse comes back as its problem, and nothing is saved.
    func saveSkill(_ draft: SkillDraft) async throws -> SkillProblem?
    func setSkillEnabled(id: String, enabled: Bool) async throws
    func deleteSkill(id: String) async throws
    /// Copies a skill as one of the user's own.
    func duplicateSkill(id: String) async throws -> SkillProblem?
    /// Reads a skill's file or folder to show before it is saved; nil: it isn't a skill.
    func readSkillFile(path: String) async throws -> SkillFile?
    func exportSkill(id: String) async throws -> SkillExport

    // MARK: Routines

    /// One page of the routines `show` picks by section, in each the one that ran last first, `limit` after the id `after`.
    func listRoutines(show: RoutinesShow, after: String?, limit: Int) async throws -> RoutinePage
    /// `listRoutines`, only those that hold every word of `query`.
    func searchRoutines(query: String, show: RoutinesShow, after: String?, limit: Int) async throws -> RoutinePage
    func countRoutines(show: RoutinesShow) async throws -> Int
    /// The next routine due, by its schedule or before a coming meeting; nil while all are paused.
    func getNextRoutineRun() async throws -> NextRoutineRun?
    func getRoutine(id: String) async throws -> Routine
    /// Saves a new routine or a routine's changes; returns its id.
    func saveRoutine(_ draft: RoutineDraft) async throws -> String
    func setRoutineEnabled(id: String, enabled: Bool) async throws
    /// What goes with a routine, for its confirmation.
    func countRoutineContents(id: String) async throws -> RoutineContents
    /// Deletes a routine with its runs and results.
    func deleteRoutine(id: String) async throws
    /// Runs a routine now, even one that is off; returns its run.
    func runRoutine(id: String) async throws -> String
    /// Try It on a drafted routine's card: saves it turned off and runs it once; returns its run.
    func tryRoutine(messageId: String, callId: String) async throws -> String
    func listRuns(routineId: String, before: ItemCursor?, limit: Int) async throws -> RunPage
    func getRun(id: String) async throws -> RoutineRun
    func stopRun(id: String) async throws
    /// Runs a failed or stopped run again.
    func retryRun(id: String) async throws
    /// The user opened a run's result.
    func markRunSeen(id: String) async throws
    /// The tools a routine can use now.
    func listRoutineTools() async throws -> RoutineTools
    func getRoutineSettings() async throws -> RoutineSettings
    func updateRoutineSettings(_ change: RoutineSettingsChange) async throws

    // MARK: Library

    /// One page of a Gallery folder, newest first, `limit` after `before`; only `tag`'s when given.
    func listGallery(kind: GalleryKind, tag: String?, before: ItemCursor?, limit: Int) async throws -> [GalleryItem]
    /// How many items a Gallery folder holds; only `tag`'s when given.
    func countGallery(kind: GalleryKind, tag: String?) async throws -> Int
    /// The Gallery item at app path `path` (a file a chat shows), however old; nil when it isn't one.
    func getGalleryItem(path: String) async throws -> GalleryItem?
    /// One page of the files kept in Knowledge that `show` picks, with their index state, newest first after `before`.
    func listKnowledge(show: KnowledgeShow, before: ItemCursor?, limit: Int) async throws -> [KnowledgeFile]
    /// How many kept files `show` picks.
    func countKnowledge(show: KnowledgeShow) async throws -> Int
    /// One page of the kept files matching `query` that `show` picks, best first, their names' matched words marked.
    func searchKnowledge(query: String, show: KnowledgeShow, cursor: String?, limit: Int) async throws -> KnowledgePage
    /// The file kept in Knowledge at `path`; nil when it isn't kept.
    func getKnowledgeFile(path: String) async throws -> KnowledgeFile?
    func hasAsset(path: String) async throws -> Bool
    /// The copy in Knowledge of the file at `source`, by its content; nil when it has none.
    func findKeptFile(source: URL) async throws -> String?
    func keepAsset(path: String) async throws
    func deleteAsset(id: String) async throws
    /// The artifact a reply shows by its app path; nil when it was deleted.
    func findArtifact(path: String) async throws -> Artifact?
    /// An artifact with its page and the earlier pages it keeps.
    func getArtifact(id: String) async throws -> ArtifactDetail
    /// A chat's artifacts, oldest first.
    func listChatArtifacts(chatId: String) async throws -> [Artifact]
    /// Every tag an artifact carries.
    func listArtifactTags() async throws -> [String]
    /// Saves an edit of the page read at version `basedOn`; refused (`artifactChanged`) when it has changed since.
    func saveArtifact(id: String, basedOn: Int, content: String) async throws -> Artifact
    /// Makes an earlier page the current one; the page it replaces is kept.
    func restoreArtifact(id: String, basedOn: Int, version: Int) async throws -> Artifact
    func setArtifactTitle(id: String, title: String) async throws
    func setArtifactTags(id: String, tags: [String]) async throws
    /// The page as one file's text that runs on its own.
    func exportArtifact(id: String) async throws -> String
    /// A bundled file an artifact's page loads, by its name.
    func artifactRuntimeFile(name: String) async -> Data?
    func getDocumentPages(path: String) async throws -> DocumentPages
    /// The words on a scanned page (from 1) of the PDF at `path` and where they are; none for a page with text.
    func readPageWords(path: String, page: Int) async throws -> [PageWord]
    /// Adds a file from disk to Knowledge (copied in, kept, indexed), its pages searched as pictures too when asked.
    func addToKnowledge(source: URL, mediaType: String, pictures: Bool) async throws -> String
    /// Turns searching a kept file's pages (or the image) as pictures on or off.
    func setFilePictures(path: String, on: Bool) async throws
    /// Saves text (an answer) as a note in Knowledge; returns its app path.
    func saveToKnowledge(title: String, text: String) async throws -> String
    /// Saves `text` as the kept text file at `path` (edited in Knowledge); it is indexed again.
    func saveKnowledgeText(path: String, text: String) async throws
    /// Where the marked-up PDF at `path` is written, for `commitMarkup` to put in its place.
    func makeDraftPath(path: String) async throws -> URL
    /// Puts the marked-up draft in the PDF's place, whole or not at all.
    func commitMarkup(path: String) async throws
    /// The style a PDF was last marked up in.
    func getMarkupStyle() async throws -> MarkupStyle
    func saveMarkupStyle(_ style: MarkupStyle) async throws
    /// An app path (`assets/…`) as the file on disk.
    func fileURL(path: String) -> URL
    /// Copies the kept file `fileURL` gave to this device, unless it is here already.
    func bringFile(_ url: URL) async

    // MARK: Activity

    /// The live work in order with its summary; `.activityChanged` says when to read it again.
    func getActivity() async -> ActivityView
    /// Clear Finished: done, failed and cancelled tasks go.
    func clearFinishedActivity() async
    /// The menu bar item's menu as it is now (read as it opens).
    func getMenuBarModel() async throws -> MenuBarModel
    /// The menu bar's Record or Join & Record for the next meeting, as its reminder's buttons do.
    func recordNextMeeting(occurrence: String, join: Bool) async

    // MARK: Local models, usage, voices

    func listLocalModels() async throws -> [LocalModel]
    func startModelDownload(id: String) async throws
    func cancelModelDownload(id: String) async throws
    func deleteModel(id: String) async throws
    func getModelMemory(id: String, contextTokens: Int, kvType: KvType) async throws -> Int
    func getFreeSpace() async throws -> Int
    /// False when the folder can't hold models.
    func setModelDirectory(_ dir: String?) async throws -> Bool
    /// The folder models are kept in; nil: the app's own.
    func getModelDirectory() async throws -> String?
    /// The on-device engine runs with settings changed since it started: Restart applies them.
    func isEngineRestartPending() async -> Bool
    func restartEngine() async throws
    func summarizeUsage(_ query: UsageQuery) async throws -> UsageSummary
    func listSessionUsage(sessionId: String) async throws -> [SessionUsage]
    /// Settings › Analytics: one period's usage report, split by model or use case.
    func getUsageReport(period: UsagePeriod, offset: Int, split: UsageSplit) async throws -> UsageReport
    /// One model or use case (`key`, as the report gives it) in the period.
    func getUsagePart(period: UsagePeriod, offset: Int, split: UsageSplit, key: String) async throws -> UsagePartPage
    /// The tools the AI used in the period, most used first.
    func listUsageTools(period: UsagePeriod, offset: Int) async throws -> [ToolUsage]
    /// Every used or saved model with its price and where it comes from.
    func listModelPrices() async throws -> [PriceRow]
    /// Why a price's fields can't be saved, checked as they are typed; nil when they can (all empty clears the price).
    func checkModelPrice(inputPer1m: Double?, outputPer1m: Double?, perMinute: Double?) -> PriceProblem?
    /// The voices `engine` speaks in, as known now. Nothing is fetched.
    func listVoices(engine: ReadAloudEngine) async throws -> VoiceList
    /// Asks the company behind `engine` for its voices when the kept list is over a day old; a failure leaves that list.
    func refreshVoices(engine: ReadAloudEngine) async throws
    /// Speaks a reply with the read-aloud engine and voice the settings name.
    func speakReply(requestId: UInt64, text: String) async throws
    /// Speaks a short sample with `engine` and `voice` (Default Models › Voice).
    func speakSample(engine: ReadAloudEngine, voice: String?) async throws
    /// Save audio: a reply spoken in the read-aloud voice, kept in Gallery › Audio; returns its app path.
    func saveSpeech(text: String) async throws -> String
    func stopSpeech()

    // MARK: Providers

    /// Settings › Providers; `scan` says how much it probes (nothing after a change; this device on Rescan).
    func listProviderSettings(scan: ProviderScan) async throws -> ProviderSettings
    /// One change to a provider; the rest of its row is kept.
    func updateProviders(_ change: ProviderChange) async throws
    /// Test Connection: lists the provider's models and saves the outcome.
    func testProvider(_ provider: String) async throws -> ConnectionCheck
    func deleteProvider(_ provider: String) async throws
    func listProviderModels(_ provider: String) async throws -> [ProviderModel]
    /// Adds the server answering at an address, switched on.
    func addLocalServer(address: String) async throws -> AddServerOutcome
    func listModelChoices(_ job: ModelJob) async throws -> ModelChoices
    func getEngineSettings() async throws -> EngineSettings
    func updateEngine(_ change: EngineChange) async throws
    func getAppleIntelligenceStatus() async -> OnDeviceAvailability

    // MARK: MCP

    func getPersonalization() async throws -> Personalization
    /// One change; a value the rules refuse comes back as its problem, and nothing is saved.
    func updatePersonalization(_ change: PersonalizationChange) async throws -> PersonalizationProblem?
    func getModelTuning() async throws -> ModelTuningSettings
    /// What the chat model is sent with every message.
    func getSystemPromptPreview() async throws -> String

    /// Settings › MCP Servers: the limits, and every server with its status.
    func getMcpSettings() async throws -> McpSettings
    /// One change; the servers it affects are reconfigured (failures reported, and saved off).
    func updateMcp(_ change: McpChange) async throws -> McpUpdate
    func getMcpServerJson(_ name: String) async throws -> String
    func getMcpConfigJson() async throws -> String
    /// Saves the servers a JSON sheet holds; `replacing` is the server being edited.
    func saveMcpServersJson(_ text: String, replacing: String?) async throws -> McpJsonOutcome
    func saveMcpConfigJson(_ text: String) async throws -> McpJsonOutcome
    func listMcpServers() async -> [McpServer]
    func listMcpTools() async -> [McpTool]
    /// The Tools menu for chat `chatId`'s next reply (a new chat's when nil).
    func getChatTools(chatId: String?) async throws -> ChatToolsMenu
    /// The + menu for chat `chatId`'s next message (a new chat's when nil).
    func getAttachOptions(chatId: String?) async throws -> AttachOptions
    /// The context ring for chat `chatId`; nil until a reply has measured the window.
    func getChatUsage(chatId: String) async throws -> ChatUsage?
    func cancelMcpToolCall(cancellationToken: String)
    func answerMcpApproval(callId: String, decision: McpDecision) async throws
    func noteNetworkRestored() async
    func getMcpHostStatus() async -> McpHostStatus
    func listCodingAgents() async throws -> [CodingAgent]
    func registerCodingAgent(_ agent: CodingAgentKind, replaceExisting: Bool) async throws -> RegistrationReport
    func unregisterCodingAgent(_ agent: CodingAgentKind) async throws -> RegistrationReport

    // MARK: Settings, system

    func getGeneral() async throws -> GeneralSettings
    func updateGeneral(_ change: GeneralChange) async throws
    func getDefaultModels() async throws -> DefaultModels
    func updateDefaultModels(_ change: DefaultModelsChange) async throws
    /// Default Models › Set up: cloud sets, then this Mac's, in order.
    func listDefaultSets() async throws -> [DefaultSetRow]
    /// A set's page: each job's model, a default gone from the provider, the provider's own models for the job.
    func reviewDefaultSet(provider: String, set: OnDeviceSet?) async throws -> DefaultSetReview
    /// Makes a set the default for every job, `choices` in place of its defaults.
    func applyDefaultSet(provider: String, set: OnDeviceSet?, choices: [JobChoice]) async throws
    func getNotifications() async throws -> NotificationSettings
    func updateNotifications(_ change: NotificationsChange) async throws
    func getIntegration(_ kind: IntegrationKind) async throws -> IntegrationSetting
    func updateIntegration(_ kind: IntegrationKind, _ change: IntegrationChange) async throws
    /// Opens a note in Apple Notes.
    func showAppleNote(id: String) async throws
    /// Where `query` matches in a meeting's chapters and transcript turns (⌘F on its page).
    func findInMeeting(id: String, query: String) async throws -> MeetingMatches
    /// `part` of a meeting written in `format`, under the app's headings (Copy and Export).
    func exportMeeting(id: String, format: MeetingExport.Format, part: MeetingExport.Part) async throws -> String
    /// One Reminders sync: Reminders' changes in `found` come back; then, unless `pullOnly`, the plan for the list.
    func syncReminders(found: [FoundReminder], scheme: String, pullOnly: Bool) async throws -> RemindersPlan?
    /// The reminder writes the app saved: their to-dos count as synced at the completion written.
    func confirmRemindersWritten(_ writes: [ReminderWrite]) async throws
    /// The to-dos the app had marked as sent to Reminders (its old `UserDefaults` state), handed over once.
    func importRemindersSent(_ todoIds: [String]) async throws
    func getStorageSettings() async throws -> StorageSettings
    /// Sets a class's keeping period; what is now too old is removed.
    func updateStorage(_ change: StorageChange) async throws
    /// Deletes everything of one class now.
    func deleteAll(_ retentionClass: RetentionClass) async throws
    func clearCache() async throws
    /// Fetches models.dev's catalog again; false when it couldn't be reached.
    func refreshModelCatalog() async -> Bool
    func getNotificationStatus() async -> NotificationStatus
    func requestNotificationPermission() async throws -> NotificationStatus
    func answerNotification(_ response: NotificationResponse)
    /// Upcoming's events in `start..<end`, with what each offers now and the meeting recorded from it.
    func listUpcoming(start: Date, end: Date) async throws -> UpcomingWeek
    func reportCalendarChanged()
    func snoozeCalendarCall(keys: [String], until: Date)
    func getHexStatus() async throws -> HexStatus
    /// The app's links for other apps, built with its `scheme`, in the order Settings lists them.
    func listUrlActionLinks(scheme: String) -> [UrlActionLink]
    /// The Hex row's state: the meeting watcher and the last catch-up.
    func getHexSync() async -> HexSyncState
    /// Sync now: imports every finished Hex meeting not yet in the app; the state after.
    func syncHex() async throws -> HexSyncState
    /// The app came forward: Rust catches up with Hex when it's due.
    func noteAppActive() async

    // MARK: Paired devices

    func listPairedDevices() async throws -> [PairedDevice]
    /// The ids of the devices connected now, then after each change.
    func connectedDevices() -> AsyncStream<Set<String>>
    /// A code that pairs one device; the one before it stops working.
    func makePairingInvite() async throws -> PairingInvite
    /// The code left the screen: it no longer works.
    func cancelPairingInvite() async
    /// Unpairs a device and ends its connection.
    func removePairedDevice(id: String) async throws
    /// Whether this computer stays awake for its paired devices while plugged in.
    func getKeepsAwake() async throws -> Bool
    func setKeepsAwake(_ on: Bool) async throws
}
