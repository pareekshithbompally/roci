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
    public var captureSource: CaptureSource
    public var transcribe: Transcribe
    /// Imports processed at once (1 is one at a time).
    public var importsAtOnce: Int
    public var maxImportsAtOnce: Int

    public init(
        hideToolCalls: Bool = false, showModelAvatars: Bool = false,
        captureSource: CaptureSource = .systemAndMicrophone, transcribe: Transcribe = .after, importsAtOnce: Int = 1,
        maxImportsAtOnce: Int = 5
    ) {
        self.hideToolCalls = hideToolCalls
        self.showModelAvatars = showModelAvatars
        self.captureSource = captureSource
        self.transcribe = transcribe
        self.importsAtOnce = importsAtOnce
        self.maxImportsAtOnce = maxImportsAtOnce
    }
}

public enum GeneralChange: Sendable, Hashable {
    case setHideToolCalls(Bool)
    case setShowModelAvatars(Bool)
    case setCaptureSource(CaptureSource)
    case setTranscribe(Transcribe)
    case setImportsAtOnce(Int)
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

    public init(engine: ReadAloudEngine = .systemVoices, voice: String? = nil) {
        self.engine = engine
        self.voice = voice
    }
}

public enum ChatTool: Sendable, Hashable {
    case meetingTools, imageGeneration, resultViews, webSearch
}

public struct ChatTools: Sendable, Hashable {
    public var meetingTools = true
    public var imageGeneration = true
    public var resultViews = true
    public var webSearch = true
    public var disabledMcpTools: [String] = []

    public init() {}
}

/// Settings › Default Models.
public struct DefaultModels: Sendable, Hashable {
    /// A model key (`provider::model`); empty when none is chosen.
    public var chatModel = ""
    /// Empty: summaries use the chat model.
    public var analyzeModel = ""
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
    case setReadAloudEngine(ReadAloudEngine)
    case setReadAloudVoice(String?)
    case setChatTitles(Bool)
    case setFollowUps(Bool)
    case setChatTool(ChatTool, on: Bool)
    case setMcpTool(key: String, on: Bool)
}

// MARK: Notifications

public enum NotificationKind: Sendable, Hashable, CaseIterable {
    case meetingReminders, detectedCalls, recordingReady, hexImports, modelDownloads, chatReplies, todoReminders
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

/// Settings › Providers › On this device › Memory: each value with its options (0 idle minutes: never; 0 cache: off;
/// 0 models: as many as fit).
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

/// A set of default models the user can apply in one step (Default Models › Provider defaults).
public struct DefaultSetRow: Sendable, Hashable, Identifiable {
    public var id: String { provider + (set.map { "\($0)" } ?? "") }
    public var provider: String
    /// The provider's name; this device's sets are worded from `set`.
    public var title: String
    public var set: OnDeviceSet?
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
        provider: String, title: String, set: OnDeviceSet? = nil, inUse: Bool = false, needsDownload: Bool = false,
        chat: String? = nil, transcription: String? = nil, readAloud: String? = nil, images: String? = nil
    ) {
        self.provider = provider
        self.title = title
        self.set = set
        self.inUse = inUse
        self.needsDownload = needsDownload
        self.chat = chat
        self.transcription = transcription
        self.readAloud = readAloud
        self.images = images
    }
}
