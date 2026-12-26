#if os(iOS)
    import Client
    import Foundation

    /// What only the computer's own app does: a paired device's screens never offer these.
    extension RemoteClient {
        public func saveChat(_ input: ChatSaveInput) async throws { throw .onlyOnComputer }
        public func getMeeting(id: String) async throws -> MeetingDetail { throw .onlyOnComputer }
        public func getMeetingTurns(id: String, from: Int, limit: Int) async throws -> MeetingTurns {
            throw .onlyOnComputer
        }
        public func listExistingMeetings(ids: [String]) async throws -> [String] { throw .onlyOnComputer }
        public func importMeeting(_ input: ImportInput) async throws -> String { throw .onlyOnComputer }
        public func renameMeeting(id: String, title: String) async throws { throw .onlyOnComputer }
        public func deleteMeeting(id: String) async throws { throw .onlyOnComputer }
        public func listCategories() async throws -> [Category] { throw .onlyOnComputer }
        public func saveMeetingNotes(meetingId: String, text: String) async throws { throw .onlyOnComputer }
        public func listTodos(query: String, show: TodoShow, meetingId: String?, limit: Int, offset: Int) async throws
            -> TodoPage
        { throw .onlyOnComputer }
        public func listMeetingTodos(meetingId: String) async throws -> [TodoItem] { throw .onlyOnComputer }
        public func saveTodo(_ input: TodoInput) async throws { throw .onlyOnComputer }
        public func setTodoCompleted(id: String, completed: Bool) async throws { throw .onlyOnComputer }
        public func deleteTodo(id: String) async throws { throw .onlyOnComputer }
        public func scheduleTodoReminder(todoId: String, fireAt: Date) async throws { throw .onlyOnComputer }
        public func removeTodoReminder(todoId: String) async throws { throw .onlyOnComputer }
        public func runMeeting(id: String) async throws -> StepOutcome { throw .onlyOnComputer }
        public func redoMeeting(id: String, from first: MeetingStep, names: [String], choices: RunChoices) async throws
            -> StepOutcome
        { throw .onlyOnComputer }
        public func restoreMeetingVersion(id: String) async throws { throw .onlyOnComputer }
        public func countName(meetingId: String, heard: String, name: String) async throws -> Int {
            throw .onlyOnComputer
        }
        public func correctName(meetingId: String, heard: String, name: String, remember: Bool) async throws
            -> PersonalizationProblem?
        { throw .onlyOnComputer }
        public func cancelMeeting(id: String) {}
        public func startRecording(_ input: RecordInput) async throws -> RecordingStart { throw .onlyOnComputer }
        public func stopRecording(saveForLater: Bool) async throws -> String? { throw .onlyOnComputer }
        public func pauseRecording() async {}
        public func resumeRecording() async throws { throw .onlyOnComputer }
        public func getRecorderState() async throws -> RecorderState { throw .onlyOnComputer }
        public func getLiveDraft() async -> LiveDraft { LiveDraft() }
        public func getRecordingNotices(meetingId: String) async -> RecordingNotices { RecordingNotices() }
        public func answerRecordingCheck(keep: Bool) {}
        public func recoverMeetings() async throws -> [String] { throw .onlyOnComputer }
        public func getPermissionState(_ kind: PermissionKind) async -> PermissionState { .needsSettings }
        public func requestPermission(_ kind: PermissionKind) async -> PermissionState { .needsSettings }
        public func startDictation() async throws -> DictationStart { throw .onlyOnComputer }
        public func stopDictation(id: String, intent: DictationIntent) {}
        public func cancelDictation(id: String) {}
        public func getDictationState() async -> DictationSnapshot? { nil }
        public func dictationLevels() -> AsyncStream<DictationLevels> { AsyncStream { $0.finish() } }
        public func startConversation(_ input: ConversationInput) async throws -> ConversationStart {
            throw .onlyOnComputer
        }
        public func noteDictationUnpasted(id: String, text: String) async {}
        public func listSpeechModels() async throws -> [SpeechModelOption] { throw .onlyOnComputer }
        public func getAppleSpeechStatus() async throws -> AppleSpeechStatus { throw .onlyOnComputer }
        public func requestAppleSpeechAccess() async throws -> Bool { throw .onlyOnComputer }
        public func prepareAppleSpeech() async throws { throw .onlyOnComputer }
        public func getIndexStats() async throws -> IndexStats { throw .onlyOnComputer }
        public func listIndexStates(kind: ItemKind) async throws -> [SourceStatus] { throw .onlyOnComputer }
        public func rebuildIndex(_ scope: IndexScope) async throws { throw .onlyOnComputer }
        public func findEntities(query: String, kind: String?, limit: Int) async throws -> [Entity] {
            throw .onlyOnComputer
        }
        public func listEntityCards(query: String, kind: String?, limit: Int) async throws -> [EntityCard] {
            throw .onlyOnComputer
        }
        public func getEntity(id: String) async throws -> EntityDetail? { throw .onlyOnComputer }
        public func prepareMeeting(for event: CalendarEvent) async throws -> [PersonBrief] { throw .onlyOnComputer }
        public func getMeetingRelations(meetingId: String) async throws -> MeetingRelations { throw .onlyOnComputer }
        public func getOverview() async throws -> Overview { throw .onlyOnComputer }
        public func listHeardNames(query: String, limit: Int) async throws -> [HeardName] { throw .onlyOnComputer }
        public func linkName(meetingId: String, heard: EntityRef, entity: String?) async throws {
            throw .onlyOnComputer
        }
        public func unlinkEntity(meetingId: String, entity: String) async throws { throw .onlyOnComputer }
        public func attachEvent(meetingId: String, event: CalendarEvent?) async throws { throw .onlyOnComputer }
        public func saveEntity(_ edit: EntityEdit) async throws -> SavedEntity { throw .onlyOnComputer }
        public func removeEntity(id: String) async throws { throw .onlyOnComputer }
        public func mergeEntities(keep: String, other: String) async throws { throw .onlyOnComputer }
        public func getSelf() async throws -> Entity? { throw .onlyOnComputer }
        public func getSelfQuestion() async throws -> SelfQuestion? { throw .onlyOnComputer }
        public func getTodoOwner(id: String) async throws -> Entity? { throw .onlyOnComputer }
        public func setSelf(person: String) async throws { throw .onlyOnComputer }
        public func getKnowledgeGraph(focus: String?, limit: Int) async throws -> KnowledgeGraph {
            throw .onlyOnComputer
        }
        public func getMemoryGraph() async throws -> MemoryGraph { throw .onlyOnComputer }
        public func saveMemory(_ input: MemoryInput) async throws -> Memory { throw .onlyOnComputer }
        public func deleteMemory(id: String) async throws { throw .onlyOnComputer }
        public func deleteAllMemories() async throws { throw .onlyOnComputer }
        public func listSkills() async throws -> [Skill] { throw .onlyOnComputer }
        public func saveSkill(_ draft: SkillDraft) async throws -> SkillProblem? { throw .onlyOnComputer }
        public func setSkillEnabled(id: String, enabled: Bool) async throws { throw .onlyOnComputer }
        public func deleteSkill(id: String) async throws { throw .onlyOnComputer }
        public func duplicateSkill(id: String) async throws -> SkillProblem? { throw .onlyOnComputer }
        public func readSkillFile(path: String) async throws -> SkillFile? { throw .onlyOnComputer }
        public func exportSkill(id: String) async throws -> SkillExport { throw .onlyOnComputer }
        public func listRoutines(show: RoutinesShow, after: String?, limit: Int) async throws -> RoutinePage {
            throw .onlyOnComputer
        }
        public func searchRoutines(query: String, show: RoutinesShow, after: String?, limit: Int) async throws
            -> RoutinePage
        { throw .onlyOnComputer }
        public func countRoutines(show: RoutinesShow) async throws -> Int { throw .onlyOnComputer }
        public func getNextRoutineRun() async throws -> NextRoutineRun? { throw .onlyOnComputer }
        public func getRoutine(id: String) async throws -> Routine { throw .onlyOnComputer }
        public func saveRoutine(_ draft: RoutineDraft) async throws -> String { throw .onlyOnComputer }
        public func setRoutineEnabled(id: String, enabled: Bool) async throws { throw .onlyOnComputer }
        public func countRoutineContents(id: String) async throws -> RoutineContents { throw .onlyOnComputer }
        public func deleteRoutine(id: String) async throws { throw .onlyOnComputer }
        public func runRoutine(id: String) async throws -> String { throw .onlyOnComputer }
        public func tryRoutine(messageId: String, callId: String) async throws -> String { throw .onlyOnComputer }
        public func listRuns(routineId: String, before: ItemCursor?, limit: Int) async throws -> RunPage {
            throw .onlyOnComputer
        }
        public func getRun(id: String) async throws -> RoutineRun { throw .onlyOnComputer }
        public func stopRun(id: String) async throws { throw .onlyOnComputer }
        public func retryRun(id: String) async throws { throw .onlyOnComputer }
        public func markRunSeen(id: String) async throws { throw .onlyOnComputer }
        public func listRoutineTools() async throws -> RoutineTools { throw .onlyOnComputer }
        public func getRoutineSettings() async throws -> RoutineSettings { throw .onlyOnComputer }
        public func updateRoutineSettings(_ change: RoutineSettingsChange) async throws { throw .onlyOnComputer }
        public func listGallery(kind: GalleryKind, tag: String?, before: ItemCursor?, limit: Int) async throws
            -> [GalleryItem]
        { throw .onlyOnComputer }
        public func countGallery(kind: GalleryKind, tag: String?) async throws -> Int { throw .onlyOnComputer }
        public func getGalleryItem(path: String) async throws -> GalleryItem? { throw .onlyOnComputer }
        public func listKnowledge(show: KnowledgeShow, before: ItemCursor?, limit: Int) async throws -> [KnowledgeFile]
        { throw .onlyOnComputer }
        public func countKnowledge(show: KnowledgeShow) async throws -> Int { throw .onlyOnComputer }
        public func searchKnowledge(query: String, show: KnowledgeShow, cursor: String?, limit: Int) async throws
            -> KnowledgePage
        { throw .onlyOnComputer }
        public func hasAsset(path: String) async throws -> Bool { throw .onlyOnComputer }
        public func keepAsset(path: String) async throws { throw .onlyOnComputer }
        public func deleteAsset(id: String) async throws { throw .onlyOnComputer }
        public func listArtifactTags() async throws -> [String] { throw .onlyOnComputer }
        public func saveArtifact(id: String, basedOn: Int, content: String) async throws -> Artifact {
            throw .onlyOnComputer
        }
        public func restoreArtifact(id: String, basedOn: Int, version: Int) async throws -> Artifact {
            throw .onlyOnComputer
        }
        public func setArtifactTitle(id: String, title: String) async throws { throw .onlyOnComputer }
        public func setArtifactTags(id: String, tags: [String]) async throws { throw .onlyOnComputer }
        public func exportArtifact(id: String) async throws -> String { throw .onlyOnComputer }
        public func getDocumentPages(path: String) async throws -> DocumentPages { throw .onlyOnComputer }
        public func readPageWords(path: String, page: Int) async throws -> [PageWord] { throw .onlyOnComputer }
        public func addToKnowledge(source: URL, mediaType: String, pictures: Bool) async throws -> String {
            throw .onlyOnComputer
        }
        public func setFilePictures(path: String, on: Bool) async throws { throw .onlyOnComputer }
        public func saveToKnowledge(title: String, text: String) async throws -> String { throw .onlyOnComputer }
        public func saveKnowledgeText(path: String, text: String) async throws { throw .onlyOnComputer }
        public func makeDraftPath(path: String) async throws -> URL { throw .onlyOnComputer }
        public func commitMarkup(path: String) async throws { throw .onlyOnComputer }
        public func getMarkupStyle() async throws -> MarkupStyle { throw .onlyOnComputer }
        public func saveMarkupStyle(_ style: MarkupStyle) async throws { throw .onlyOnComputer }
        public func getActivity() async -> ActivityView { ActivityView() }
        public func clearFinishedActivity() async {}
        public func getMenuBarModel() async throws -> MenuBarModel { throw .onlyOnComputer }
        public func recordNextMeeting(occurrence: String, join: Bool) async {}
        public func listLocalModels() async throws -> [LocalModel] { throw .onlyOnComputer }
        public func startModelDownload(id: String) async throws { throw .onlyOnComputer }
        public func cancelModelDownload(id: String) async throws { throw .onlyOnComputer }
        public func deleteModel(id: String) async throws { throw .onlyOnComputer }
        public func getModelMemory(id: String, contextTokens: Int, kvType: KvType) async throws -> Int {
            throw .onlyOnComputer
        }
        public func getFreeSpace() async throws -> Int { throw .onlyOnComputer }
        public func setModelDirectory(_ dir: String?) async throws -> Bool { throw .onlyOnComputer }
        public func getModelDirectory() async throws -> String? { throw .onlyOnComputer }
        public func isEngineRestartPending() async -> Bool { false }
        public func restartEngine() async throws { throw .onlyOnComputer }
        public func summarizeUsage(_ query: UsageQuery) async throws -> UsageSummary { throw .onlyOnComputer }
        public func listSessionUsage(sessionId: String) async throws -> [SessionUsage] { throw .onlyOnComputer }
        public func getUsageReport(period: UsagePeriod, offset: Int, split: UsageSplit) async throws -> UsageReport {
            throw .onlyOnComputer
        }
        public func getUsagePart(period: UsagePeriod, offset: Int, split: UsageSplit, key: String) async throws
            -> UsagePartPage
        { throw .onlyOnComputer }
        public func listUsageTools(period: UsagePeriod, offset: Int) async throws -> [ToolUsage] {
            throw .onlyOnComputer
        }
        public func listModelPrices() async throws -> [PriceRow] { throw .onlyOnComputer }
        public func checkModelPrice(inputPer1m: Double?, outputPer1m: Double?, perMinute: Double?) -> PriceProblem? {
            nil
        }
        public func listVoices(engine: ReadAloudEngine) async throws -> VoiceList { throw .onlyOnComputer }
        public func refreshVoices(engine: ReadAloudEngine) async throws { throw .onlyOnComputer }
        public func speakReply(requestId: UInt64, text: String) async throws { throw .onlyOnComputer }
        public func speakSample(engine: ReadAloudEngine, voice: String?) async throws { throw .onlyOnComputer }
        public func saveSpeech(text: String) async throws -> String { throw .onlyOnComputer }
        public func stopSpeech() {}
        public func listProviderSettings(scan: ProviderScan) async throws -> ProviderSettings { throw .onlyOnComputer }
        public func updateProviders(_ change: ProviderChange) async throws { throw .onlyOnComputer }
        public func testProvider(_ provider: String) async throws -> ConnectionCheck { throw .onlyOnComputer }
        public func deleteProvider(_ provider: String) async throws { throw .onlyOnComputer }
        public func listProviderModels(_ provider: String) async throws -> [ProviderModel] { throw .onlyOnComputer }
        public func addLocalServer(address: String) async throws -> AddServerOutcome { throw .onlyOnComputer }
        public func getEngineSettings() async throws -> EngineSettings { throw .onlyOnComputer }
        public func updateEngine(_ change: EngineChange) async throws { throw .onlyOnComputer }
        public func getAppleIntelligenceStatus() async -> OnDeviceAvailability { .unsupportedSystem }
        public func getPersonalization() async throws -> Personalization { throw .onlyOnComputer }
        public func updatePersonalization(_ change: PersonalizationChange) async throws -> PersonalizationProblem? {
            throw .onlyOnComputer
        }
        public func getModelTuning() async throws -> ModelTuningSettings { throw .onlyOnComputer }
        public func getSystemPromptPreview() async throws -> String { throw .onlyOnComputer }
        public func getMcpSettings() async throws -> McpSettings { throw .onlyOnComputer }
        public func updateMcp(_ change: McpChange) async throws -> McpUpdate { throw .onlyOnComputer }
        public func getMcpServerJson(_ name: String) async throws -> String { throw .onlyOnComputer }
        public func getMcpConfigJson() async throws -> String { throw .onlyOnComputer }
        public func saveMcpServersJson(_ text: String, replacing: String?) async throws -> McpJsonOutcome {
            throw .onlyOnComputer
        }
        public func saveMcpConfigJson(_ text: String) async throws -> McpJsonOutcome { throw .onlyOnComputer }
        public func listMcpServers() async -> [McpServer] { [] }
        public func listMcpTools() async -> [McpTool] { [] }
        public func cancelMcpToolCall(cancellationToken: String) {}
        public func noteNetworkRestored() async {}
        public func getMcpHostStatus() async -> McpHostStatus {
            McpHostStatus(listening: false, clients: 0, agents: [])
        }
        public func listCodingAgents() async throws -> [CodingAgent] { throw .onlyOnComputer }
        public func registerCodingAgent(_ agent: CodingAgentKind, replaceExisting: Bool) async throws
            -> RegistrationReport
        { throw .onlyOnComputer }
        public func unregisterCodingAgent(_ agent: CodingAgentKind) async throws -> RegistrationReport {
            throw .onlyOnComputer
        }
        public func getGeneral() async throws -> GeneralSettings { throw .onlyOnComputer }
        public func updateGeneral(_ change: GeneralChange) async throws { throw .onlyOnComputer }
        public func listDefaultSets() async throws -> [DefaultSetRow] { throw .onlyOnComputer }
        public func reviewDefaultSet(provider: String, set: OnDeviceSet?) async throws -> DefaultSetReview {
            throw .onlyOnComputer
        }
        public func applyDefaultSet(provider: String, set: OnDeviceSet?, choices: [JobChoice]) async throws {
            throw .onlyOnComputer
        }
        public func getNotifications() async throws -> NotificationSettings { throw .onlyOnComputer }
        public func updateNotifications(_ change: NotificationsChange) async throws { throw .onlyOnComputer }
        public func getIntegration(_ kind: IntegrationKind) async throws -> IntegrationSetting { throw .onlyOnComputer }
        public func updateIntegration(_ kind: IntegrationKind, _ change: IntegrationChange) async throws {
            throw .onlyOnComputer
        }
        public func showAppleNote(id: String) async throws { throw .onlyOnComputer }
        public func findInMeeting(id: String, query: String) async throws -> MeetingMatches { throw .onlyOnComputer }
        public func exportMeeting(id: String, format: MeetingExport.Format, part: MeetingExport.Part) async throws
            -> String
        { throw .onlyOnComputer }
        public func syncReminders(found: [FoundReminder], scheme: String, pullOnly: Bool) async throws -> RemindersPlan?
        { throw .onlyOnComputer }
        public func confirmRemindersWritten(_ writes: [ReminderWrite]) async throws { throw .onlyOnComputer }
        public func importRemindersSent(_ todoIds: [String]) async throws { throw .onlyOnComputer }
        public func getStorageSettings() async throws -> StorageSettings { throw .onlyOnComputer }
        public func updateStorage(_ change: StorageChange) async throws { throw .onlyOnComputer }
        public func deleteAll(_ retentionClass: RetentionClass) async throws { throw .onlyOnComputer }
        public func clearCache() async throws { throw .onlyOnComputer }
        public func refreshModelCatalog() async -> Bool { false }
        public func getNotificationStatus() async -> NotificationStatus { .unsupported }
        public func requestNotificationPermission() async throws -> NotificationStatus { throw .onlyOnComputer }
        public func answerNotification(_ response: NotificationResponse) {}
        public func listUpcoming(start: Date, end: Date) async throws -> UpcomingWeek { throw .onlyOnComputer }
        public func reportCalendarChanged() {}
        public func snoozeCalendarCall(keys: [String], until: Date) {}
        public func getHexStatus() async throws -> HexStatus { throw .onlyOnComputer }
        public func listUrlActionLinks(scheme: String) -> [UrlActionLink] { [] }
        public func getHexSync() async -> HexSyncState { HexSyncState() }
        public func syncHex() async throws -> HexSyncState { throw .onlyOnComputer }
        public func noteAppActive() async {}
        public func listPairedDevices() async throws -> [PairedDevice] { throw .onlyOnComputer }
        public func connectedDevices() -> AsyncStream<Set<String>> { AsyncStream { $0.finish() } }
        public func makePairingInvite() async throws -> PairingInvite { throw .onlyOnComputer }
        public func cancelPairingInvite() async {}
        public func removePairedDevice(id: String) async throws { throw .onlyOnComputer }
        public func getKeepsAwake() async throws -> Bool { throw .onlyOnComputer }
        public func setKeepsAwake(_ on: Bool) async throws { throw .onlyOnComputer }
    }

    extension Error where Self == ClientError {
        static var onlyOnComputer: ClientError { ClientError(code: .unavailable, detail: "only on the computer") }
    }
#endif
