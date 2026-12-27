import Foundation

// Settings areas as Rust reads them (docs/adr/0027): each read whole, changed one field at a time by its change.

// MARK: General

/// When a recording is transcribed.
public enum Transcribe: Sendable, Hashable, CaseIterable {
    case live, after, manual
}

/// Settings › General.
public struct GeneralSettings: Sendable, Hashable {
    public var hideToolCalls: Bool
    public var showModelAvatars: Bool
    /// The new chat page has no suggestion cards.
    public var hideStartCards: Bool
    public var captureSource: CaptureSource
    public var transcribe: Transcribe
    /// Imports processed at once (1 is one at a time).
    public var importsAtOnce: Int
    public var maxImportsAtOnce: Int
    /// Document search reorders its passages with the reranker: one more model, a little slower.
    public var refineSearch: Bool
    /// Minutes with nothing heard before the recording check asks; nil is Off.
    public var silenceCheckMinutes: Int?
    /// The minutes the check offers, as Rust allows them (Off besides).
    public var silenceCheckOptions: [Int]
    /// Minutes the check waits for an answer before it stops the recording and saves it for later.
    public var silenceAnswerMinutes: Int
    /// The first-run setup was finished or skipped.
    public var onboarded: Bool

    public init(
        hideToolCalls: Bool = false, showModelAvatars: Bool = false, hideStartCards: Bool = false,
        captureSource: CaptureSource = .systemAndMicrophone, transcribe: Transcribe = .after, importsAtOnce: Int = 1,
        maxImportsAtOnce: Int = 5, refineSearch: Bool = false, silenceCheckMinutes: Int? = 5,
        silenceCheckOptions: [Int] = [1, 2, 5, 10], silenceAnswerMinutes: Int = 2, onboarded: Bool = true
    ) {
        self.hideToolCalls = hideToolCalls
        self.showModelAvatars = showModelAvatars
        self.hideStartCards = hideStartCards
        self.captureSource = captureSource
        self.transcribe = transcribe
        self.importsAtOnce = importsAtOnce
        self.maxImportsAtOnce = maxImportsAtOnce
        self.refineSearch = refineSearch
        self.silenceCheckMinutes = silenceCheckMinutes
        self.silenceCheckOptions = silenceCheckOptions
        self.silenceAnswerMinutes = silenceAnswerMinutes
        self.onboarded = onboarded
    }
}

public enum GeneralChange: Sendable, Hashable {
    case setHideToolCalls(Bool)
    case setShowModelAvatars(Bool)
    case setHideStartCards(Bool)
    case setCaptureSource(CaptureSource)
    case setTranscribe(Transcribe)
    case setRefineSearch(Bool)
    case setImportsAtOnce(Int)
    /// One of the check's minutes options, or nil for Off.
    case setSilenceCheckMinutes(Int?)
    case setOnboarded(Bool)
}

// MARK: Default Models

/// A provider-and-model pair (transcription, images).
public struct ModelRef: Sendable, Hashable {
    public var provider: String
    public var model: String

    public init(provider: String, model: String) {
        self.provider = provider
        self.model = model
    }
}

/// A job a model is chosen for.
public enum ModelChoiceJob: Sendable, Hashable {
    case chat, summary, transcription, image, readAloud
}

public enum ReadAloudEngine: Sendable, Hashable {
    case systemVoices
    case model(id: String)
}

public struct ReadAloud: Sendable, Hashable {
    public var engine: ReadAloudEngine
    public var voice: String?
    /// Highlight each word: whether it's on, and whether a downloaded on-device speech model can do it (Rust decides).
    public var wordTimings: WordTimings

    public init(engine: ReadAloudEngine = .systemVoices, voice: String? = nil, wordTimings: WordTimings = .init()) {
        self.engine = engine
        self.voice = voice
        self.wordTimings = wordTimings
    }
}

/// Highlight each word: whether it's on, and whether a downloaded on-device speech model can do it.
public struct WordTimings: Sendable, Hashable {
    public var on: Bool
    public var available: Bool

    public init(on: Bool = false, available: Bool = false) {
        self.on = on
        self.available = available
    }
}

public enum ChatTool: Sendable, Hashable {
    case meetingTools, todos, settings, skills, imageGeneration, audioGeneration, resultViews, artifacts, webSearch,
        appleNotes, appleCalendar
}

public struct ChatTools: Sendable, Hashable {
    public var meetingTools = true
    public var todos = true
    public var settings = true
    public var skills = true
    public var imageGeneration = true
    public var audioGeneration = true
    public var resultViews = true
    public var artifacts = true
    public var webSearch = true
    public var appleNotes = true
    public var appleCalendar = true
    public var disabledMcpTools: [String] = []

    public init() {}
}

/// Settings › Default Models.
public struct DefaultModels: Sendable, Hashable {
    /// A model key (`provider::model`); empty when none is chosen.
    public var chatModel = ""
    /// Empty: summaries use the chat model.
    public var analyzeModel = ""
    /// The key summaries run on: the Summary model's, else the chat model's (Rust's rule).
    public var summaryModel = ""
    public var transcription: ModelRef?
    public var image: ModelRef?
    public var readAloud = ReadAloud()
    public var chatTitles = true
    public var followUps = true
    public var chatTools = ChatTools()

    public init() {}
}

public enum DefaultModelsChange: Sendable, Hashable {
    case setChatModel(String)
    case setAnalyzeModel(String)
    case setTranscriptionModel(ModelRef?)
    case setImageModel(ModelRef?)
    /// A voice is its engine's, so the two are saved together; no voice: the engine's default.
    case setReadAloud(ReadAloudEngine, voice: String?)
    case setReadAloudWordTimings(Bool)
    case setChatTitles(Bool)
    case setFollowUps(Bool)
    case setChatTool(ChatTool, on: Bool)
    /// MCP tools switched on or off together: one tool, or a whole server.
    case setMcpTools(keys: [String], on: Bool)
}

// MARK: Notifications

public enum NotificationKind: Sendable, Hashable, CaseIterable {
    case meetingReminders, detectedCalls, recordingReady, hexImports, modelDownloads, chatReplies, todoReminders
    case dictations, routineResults
}

public struct NotificationPrefs: Sendable, Hashable {
    public var on: [NotificationKind: Bool]
    public var meetingLeadMinutes: Int

    public init(on: [NotificationKind: Bool] = [:], meetingLeadMinutes: Int = 2) {
        self.on = on
        self.meetingLeadMinutes = meetingLeadMinutes
    }

    public func isOn(_ kind: NotificationKind) -> Bool { on[kind] ?? false }
}

/// Settings › Notifications: the switches, the kinds this Mac offers in order, and the lead times offered.
public struct NotificationSettings: Sendable, Hashable {
    public var prefs: NotificationPrefs
    /// The kinds this Mac sends, in order.
    public var kinds: [NotificationKind]
    public var meetingLeadMinutesOptions: [Int]

    public init(
        prefs: NotificationPrefs = .init(), kinds: [NotificationKind] = [], meetingLeadMinutesOptions: [Int] = []
    ) {
        self.prefs = prefs
        self.kinds = kinds
        self.meetingLeadMinutesOptions = meetingLeadMinutesOptions
    }
}

public enum NotificationsChange: Sendable, Hashable {
    case setKind(NotificationKind, on: Bool)
    case setMeetingLeadMinutes(Int)
}

// MARK: Integrations

public enum IntegrationKind: Sendable, Hashable, CaseIterable {
    case appleIntelligence, calendar, reminders, appleNotes, spotlight, hex
}

/// An integration's switch, with the fields some carry.
public struct IntegrationSetting: Sendable, Hashable {
    public var enabled: Bool
    /// Apple Notes: when it was turned on; meetings from before aren't sent.
    public var since: Date?
    /// Reminders: the EventKit list synced with.
    public var listId: String?

    public init(enabled: Bool = false, since: Date? = nil, listId: String? = nil) {
        self.enabled = enabled
        self.since = since
        self.listId = listId
    }
}

public enum IntegrationChange: Sendable, Hashable {
    case setEnabled(Bool)
    case setListId(String?)
}

// MARK: Engine

/// Settings › Providers › On this device › Memory: each value with its options.
public struct EngineSettings: Sendable, Hashable {
    public var idleMinutes: Int
    public var memoryMarginMib: Int
    public var cacheRamMib: Int
    public var modelsMax: Int
    public var idleMinutesOptions: [Int]
    public var memoryMarginMibOptions: [Int]
    public var cacheRamMibOptions: [Int]
    public var modelsMaxOptions: [Int]
    public var restartPending: Bool

    public init(
        idleMinutes: Int = 5, memoryMarginMib: Int = 1024, cacheRamMib: Int = 1024, modelsMax: Int = 0,
        idleMinutesOptions: [Int] = [], memoryMarginMibOptions: [Int] = [], cacheRamMibOptions: [Int] = [],
        modelsMaxOptions: [Int] = [], restartPending: Bool = false
    ) {
        self.idleMinutes = idleMinutes
        self.memoryMarginMib = memoryMarginMib
        self.cacheRamMib = cacheRamMib
        self.modelsMax = modelsMax
        self.idleMinutesOptions = idleMinutesOptions
        self.memoryMarginMibOptions = memoryMarginMibOptions
        self.cacheRamMibOptions = cacheRamMibOptions
        self.modelsMaxOptions = modelsMaxOptions
        self.restartPending = restartPending
    }
}

public enum EngineChange: Sendable, Hashable {
    case setIdleMinutes(Int)
    case setMemoryMarginMib(Int)
    case setCacheRamMib(Int)
    case setModelsMax(Int)
}

// MARK: Default sets

/// This device's sets of default models.
public enum OnDeviceSet: Sendable, Hashable {
    case western, indic
}

/// Where a set's models run, in the screen's order: a cloud provider, a server running here, this Mac's own models.
public enum SetGroup: Sendable, Hashable {
    case cloud, local, onDevice
}

/// A set of default models the user can apply in one step (Default Models › Set up).
public struct DefaultSetRow: Sendable, Hashable, Identifiable {
    public var id: String { provider + (set.map { "\($0)" } ?? "") }
    public var provider: String
    /// The provider's name; this device's sets are worded from `set`.
    public var title: String
    public var set: OnDeviceSet?
    public var group: SetGroup
    /// A cloud provider with no API key yet.
    public var needsKey: Bool
    /// The settings hold it now.
    public var inUse: Bool
    /// One of this device's models in it isn't downloaded yet.
    public var needsDownload: Bool
    /// The models it holds, by name; nil: the job has none in it.
    public var chat: String?
    public var transcription: String?
    public var readAloud: String?
    public var images: String?

    public init(
        provider: String, title: String, set: OnDeviceSet? = nil, group: SetGroup = .cloud, needsKey: Bool = false,
        inUse: Bool = false, needsDownload: Bool = false, chat: String? = nil, transcription: String? = nil,
        readAloud: String? = nil, images: String? = nil
    ) {
        self.provider = provider
        self.title = title
        self.set = set
        self.group = group
        self.needsKey = needsKey
        self.inUse = inUse
        self.needsDownload = needsDownload
        self.chat = chat
        self.transcription = transcription
        self.readAloud = readAloud
        self.images = images
    }
}

/// A set's page: each job's model, a default gone from the provider, and the provider's own models for the job.
public struct DefaultSetReview: Sendable, Hashable {
    public var jobs: [JobReview]

    public init(jobs: [JobReview]) {
        self.jobs = jobs
    }
}

/// One job of a set: its model, the default its provider no longer lists, and the provider's models that can do it.
public struct JobReview: Sendable, Hashable, Identifiable {
    public var id: ModelChoiceJob { job }
    public var job: ModelChoiceJob
    public var model: String?
    public var name: String?
    public var gone: String?
    public var options: [JobOption]

    public init(
        job: ModelChoiceJob, model: String? = nil, name: String? = nil, gone: String? = nil, options: [JobOption] = []
    ) {
        self.job = job
        self.model = model
        self.name = name
        self.gone = gone
        self.options = options
    }
}

public struct JobOption: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String

    public init(id: String, name: String) {
        self.id = id
        self.name = name
    }
}

/// The user's pick for one job of a set, in place of its default.
public struct JobChoice: Sendable, Hashable {
    public var job: ModelChoiceJob
    public var model: String

    public init(job: ModelChoiceJob, model: String) {
        self.job = job
        self.model = model
    }
}

// MARK: Storage

/// What the user sets a keeping period for, in Settings' order.
public enum RetentionClass: Sendable, Hashable, CaseIterable {
    case meetings, recordings, chats, images, dictations
}

/// One class's keeping period (nil: forever) and what it holds now.
public struct RetentionRow: Sendable, Hashable, Identifiable {
    public var id: RetentionClass { retentionClass }
    public var retentionClass: RetentionClass
    public var days: Int?
    public var count: Int
    /// The files' size, for recordings and images.
    public var bytes: Int?
    /// The offered periods that would remove items now (Rust decides; the app asks first).
    public var shorterDays: [Int]

    public init(
        retentionClass: RetentionClass, days: Int? = nil, count: Int = 0, bytes: Int? = nil, shorterDays: [Int] = []
    ) {
        self.retentionClass = retentionClass
        self.days = days
        self.count = count
        self.bytes = bytes
        self.shorterDays = shorterDays
    }
}

/// What the search index holds for meetings or chats.
public struct IndexRow: Sendable, Hashable, Identifiable {
    public var id: Bool { meetings }
    public var meetings: Bool
    public var indexed: Int
    public var total: Int
    public var pieces: Int
    /// Every item is indexed.
    public var synced: Bool

    public init(meetings: Bool, indexed: Int = 0, total: Int = 0, pieces: Int = 0, synced: Bool = true) {
        self.meetings = meetings
        self.indexed = indexed
        self.total = total
        self.pieces = pieces
        self.synced = synced
    }
}

/// Settings › Storage.
public struct StorageSettings: Sendable, Hashable {
    public var dataFolder = ""
    public var retention: [RetentionRow] = RetentionClass.allCases.map { RetentionRow(retentionClass: $0) }
    public var retentionDaysOptions: [Int] = [30, 90, 120]
    public var databaseBytes = 0
    public var cacheBytes = 0
    public var modelsBytes = 0
    public var totalBytes = 0
    public var index: [IndexRow] = [IndexRow(meetings: true), IndexRow(meetings: false)]

    public init() {}
}

public enum StorageChange: Sendable, Hashable {
    /// nil: forever.
    case setRetention(RetentionClass, days: Int?)
}
