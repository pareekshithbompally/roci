import Foundation

/// What `MockClient` holds: an in-memory backend that tests and previews read and change.
public struct MockState: Sendable {
    public var capabilities = Capabilities(
        appleOnDeviceModel: true, appleSpeech: true, voiceConversation: true, documentReader: true, calendar: true,
        notifications: true, callDetection: true, llamaServer: true, localEmbeddingModel: true, systemAudio: true,
        mcp: true)
    public var meetings: [String: MeetingDetail] = [:]
    public var chats: [String: Chat] = [:]
    /// Each chat's messages, in order (a message's index is its `seq`), by chat id.
    public var chatMessages: [String: [ChatMessage]] = [:]
    public var todos: [String: TodoItem] = [:]
    public var memories: [String: Memory] = [:]
    public var memoryEntities: [MemoryEntity] = []
    public var knowledgeGraph = KnowledgeGraph(nodes: [], edges: [])
    public var entities: [String: EntityDetail] = [:]
    /// The names meetings heard that are in no one's card.
    public var heardNames: [HeardName] = []
    /// The entity the user said they are.
    public var selfId: String?
    /// Who the user is asked whether they are.
    public var selfGuess: String?
    public var personBriefs: [PersonBrief] = []
    public var meetingRelations: [String: MeetingRelations] = [:]
    public var dictations: [String: Dictation] = [:]
    public var assets: [String: Asset] = [:]
    /// The Gallery's images and kept speech, by id.
    public var gallery: [String: GalleryItem] = [:]
    /// Artifacts with their pages, by id, and the earlier pages each keeps, by version.
    public var artifacts: [String: ArtifactDetail] = [:]
    public var artifactPages: [String: [Int: String]] = [:]
    public var general = GeneralSettings()
    public var defaultModels = DefaultModels()
    public var keepsAwake = false
    public var pairedDevices = [
        PairedDevice(id: "phone-1", name: "iPhone", pairedAt: .now - 86_400 * 9, lastSeenAt: .now),
        PairedDevice(id: "phone-2", name: "Work iPhone", pairedAt: .now - 86_400 * 30, lastSeenAt: .now - 86_400),
    ]
    public var notifications = NotificationSettings(
        kinds: NotificationKind.allCases, meetingLeadMinutesOptions: [1, 2, 5, 10])
    public var integrations: [IntegrationKind: IntegrationSetting] = [:]
    public var providerSettings = ProviderSettings()
    /// What Add Model lists, by provider.
    public var providerModels: [String: [ProviderModel]] = [:]
    /// Test Connection's canned outcome, by provider; none: ok with the listed models' count.
    public var connectionChecks: [String: ConnectionCheck] = [:]
    /// Add Server's canned outcome; none: saved as `local:<address>`.
    public var addServerOutcome: AddServerOutcome?
    public var engine = EngineSettings()
    public var defaultSets: [DefaultSetRow] = []
    public var storage = StorageSettings()
    public var skills: [Skill] = []
    /// The problem every skill save answers (canned); nil: saved.
    public var skillProblem: SkillProblem?
    /// What a chosen skill file reads as; nil: it isn't a skill.
    public var skillFile: SkillFile?
    /// The list's order, each run newest first.
    public var routines: [Routine] = []
    public var routineRuns: [RoutineRun] = []
    public var routineTools = RoutineTools()
    public var routineSettings = RoutineSettings()
    public var personalization = Personalization()
    /// The problem every Personalization change answers (canned); nil: saved.
    public var personalizationProblem: PersonalizationProblem?
    public var modelTuning = ModelTuningSettings()
    public var modelDirectory: String?
    public var appleIntelligence: OnDeviceAvailability = .available
    public var engineRestartPending = false
    public var localModels: [LocalModel] = []
    /// The live work `getActivity` returns, in order; empty unless a test or the harness sets it.
    public var activity: [ActivityItem] = []
    /// The menu `getMenuBarModel` returns; empty unless a test sets it.
    public var menuBar = MenuBarModel()
    public var modelChoices: [ModelJob: ModelChoices] = [:]
    public var speechModels: [SpeechModelOption] = []
    /// How long a method takes to answer (a slow company, a page still loading), for the ones that wait.
    public var delays: [String: Duration] = [:]
    /// How long each `speakSample` takes, in turn; then none at all.
    public var sampleLengths: [Duration] = []
    /// Each engine's voices as known.
    public var voices: [ReadAloudEngine: VoiceList] = [:]
    /// The redos asked for, and how the next one ends.
    public var redone: [(step: MeetingStep, names: [String], choices: RunChoices)] = []
    public var redoOutcome = StepOutcome.done
    public var mcpConfig = #"{"mcpServers":{}}"#
    public var mcp = McpSettings()
    /// What an MCP change and a JSON sheet's save answer (canned).
    public var mcpUpdate = McpUpdate()
    public var mcpJsonOutcome = McpJsonOutcome.saved(McpUpdate())
    public var mcpServers: [McpServer] = []
    public var mcpTools: [McpTool] = []
    /// What the + menu offers.
    public var attachOptions = AttachOptions(
        items: [.init(kind: .pdfs, extensions: ["pdf"]), .init(kind: .textFiles, extensions: ["txt", "md"])],
        canLookUp: true, takesImages: false, maxFiles: 10)
    /// What the context ring shows; nil hides it.
    public var chatUsage: ChatUsage?
    /// What the Tools menu shows.
    public var chatTools = ChatToolsMenu(
        model: "Mock", takesTools: true, webSearch: .init(on: true, available: false),
        imageGeneration: .init(on: true, available: false), audioGeneration: .init(on: true, available: true),
        resultViews: .init(on: true, available: true), artifacts: .init(on: true, available: true),
        meetings: .init(on: true, available: true), todos: .init(on: true, available: true),
        memory: .init(on: true, available: true), settings: .init(on: true, available: true),
        skills: .init(on: true, available: true),
        appleNotes: .init(on: true, available: true),
        appleCalendar: .init(on: true, available: true), servers: [], askBeforeRunning: true,
        tokensEachMessage: 0)
    public var codingAgents: [CodingAgent] = []
    /// Upcoming's occurrences, as Rust would hand them over.
    public var upcoming: [UpcomingEvent] = []
    public var recorder: RecorderState = .idle
    /// The dictation running now, until it ends, where it is and since when.
    public var dictationId: String?
    public var dictationState: DictationState = .starting
    public var dictationChangedAt = Date()
    /// What a dictation hears: band frames, on `dictationLevels()`, and its words.
    public var dictationBands: [[Float]] = [[-42, -50, -58], [-24, -30, -46], [-30, -36, -52]]
    public var dictationText = "Dictated text"
    /// Stop leaves the dictation transcribing, for a cancel to end it.
    public var dictationWaitsInTranscribing = false
    /// `startDictation` waits after `starting`, before it answers, until `releaseStart()`.
    public var dictationHoldsStart = false
    /// The dictation stays `starting` (its model loading, no audio yet): Stop then ends it `cancelled`.
    public var dictationStaysStarting = false
    /// The live text is lost once it records (`dictationLiveLost`).
    public var dictationLosesLive = false
    /// Why its words fail to come back: Stop ends it `failed` with this reason; nil, they come back.
    public var dictationFails: DictationFailure?
    /// How each permission stands: one that isn't `ready` makes Record and Dictate answer `missingPermission`.
    public var permissions: [PermissionKind: PermissionState] = [.microphone: .ready, .systemAudio: .ready]
    public var notificationStatus: NotificationStatus = .authorized
    public var liveDraft = LiveDraft()
    /// The events of the next chat reply, before its `finished`; nil echoes the prompt.
    public var chatScript: [ChatEvent]?
    /// Replies without a script stream a long answer at a fast model's speed, in uneven chunks.
    public var streamsLikeAModel = false
    /// The follow-ups a finished reply ends with.
    public var replySuggestions: [String] = []
    /// Methods that throw once, by name (`"streamChat"`), on their next call.
    public var failures: [String: ClientError] = [:]
    /// Every method called, by name, in order.
    public var calls: [String] = []

    public init() {}
}

extension MockState {
    /// The first of `kinds` that isn't ready, and how it stands.
    func missingPermission(_ kinds: [PermissionKind]) -> (PermissionKind, PermissionState)? {
        kinds.lazy.map { ($0, permissions[$0] ?? .needsRequest) }.first { $0.1 != .ready }
    }

    /// Changes a stored provider row (cloud or server), keeping the rest of it; a provider not listed gets a row.
    mutating func editProvider(_ provider: String, _ edit: (inout ProviderSetting) -> Void) {
        if let i = providerSettings.providers.firstIndex(where: { $0.provider == provider }) {
            edit(&providerSettings.providers[i])
        } else if let i = providerSettings.servers.firstIndex(where: { $0.provider == provider }) {
            edit(&providerSettings.servers[i])
        } else {
            var row = ProviderSetting(provider: provider, title: provider, saved: true)
            edit(&row)
            providerSettings.providers.append(row)
        }
    }
}
