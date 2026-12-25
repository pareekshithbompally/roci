import Bindings
import Client
import Foundation

// MARK: General

extension Transcribe {
    init(_ value: Bindings.Transcribe) {
        switch value {
        case .live: self = .live
        case .after: self = .after
        case .manual: self = .manual
        }
    }

    var bindings: Bindings.Transcribe {
        switch self {
        case .live: .live
        case .after: .after
        case .manual: .manual
        }
    }
}

extension GeneralSettings {
    init(_ value: Bindings.GeneralSettings) {
        self.init(
            hideToolCalls: value.hideToolCalls,
            showModelAvatars: value.showModelAvatars,
            captureSource: CaptureSource(value.captureSource),
            transcribe: Transcribe(value.transcribe),
            importsAtOnce: Int(value.importsAtOnce),
            maxImportsAtOnce: Int(value.maxImportsAtOnce),
            refineSearch: value.refineSearch,
            silenceCheckMinutes: value.silenceCheckMinutes.map(Int.init),
            silenceCheckOptions: value.silenceCheckOptions.map(Int.init),
            silenceAnswerMinutes: Int(value.silenceAnswerMinutes),
            onboarded: value.onboarded
        )
    }
}

extension GeneralChange {
    var bindings: Bindings.GeneralChange {
        switch self {
        case .setHideToolCalls(let on): .setHideToolCalls(on: on)
        case .setShowModelAvatars(let on): .setShowModelAvatars(on: on)
        case .setCaptureSource(let source): .setCaptureSource(source: source.bindings)
        case .setTranscribe(let when): .setTranscribe(when: when.bindings)
        case .setImportsAtOnce(let count): .setImportsAtOnce(count: UInt32(clamping: count))
        case .setRefineSearch(let on): .setRefineSearch(on: on)
        case .setSilenceCheckMinutes(let minutes): .setSilenceCheckMinutes(minutes: minutes.map { UInt8(clamping: $0) })
        case .setOnboarded(let done): .setOnboarded(done: done)
        }
    }
}

// MARK: Default Models

extension ModelRef {
    init(_ value: Bindings.ModelRef) {
        self.init(provider: value.provider, model: value.model)
    }

    var bindings: Bindings.ModelRef { .init(provider: provider, model: model) }
}

extension ModelChoiceJob {
    init(_ value: Bindings.ModelChoiceJob) {
        switch value {
        case .chat: self = .chat
        case .summary: self = .summary
        case .transcription: self = .transcription
        case .image: self = .image
        case .readAloud: self = .readAloud
        }
    }

    var bindings: Bindings.ModelChoiceJob {
        switch self {
        case .chat: .chat
        case .summary: .summary
        case .transcription: .transcription
        case .image: .image
        case .readAloud: .readAloud
        }
    }
}

extension ReadAloudEngine {
    init(_ value: Bindings.ReadAloudEngine) {
        switch value {
        case .systemVoices: self = .systemVoices
        case .model(let id): self = .model(id: id)
        }
    }

    var bindings: Bindings.ReadAloudEngine {
        switch self {
        case .systemVoices: .systemVoices
        case .model(let id): .model(id: id)
        }
    }
}

extension ChatTool {
    var bindings: Bindings.ChatTool {
        switch self {
        case .meetingTools: .meetingTools
        case .todos: .todos
        case .settings: .settings
        case .skills: .skills
        case .imageGeneration: .imageGeneration
        case .audioGeneration: .audioGeneration
        case .resultViews: .resultViews
        case .artifacts: .artifacts
        case .webSearch: .webSearch
        case .appleNotes: .appleNotes
        case .appleCalendar: .appleCalendar
        }
    }
}

extension DefaultModels {
    init(_ value: Bindings.DefaultModels) {
        self.init()
        chatModel = value.chatModel
        analyzeModel = value.analyzeModel
        summaryModel = value.summaryModel
        transcription = value.transcription.map(ModelRef.init)
        image = value.image.map(ModelRef.init)
        readAloud = ReadAloud(
            engine: ReadAloudEngine(value.readAloud.engine), voice: value.readAloud.voice,
            wordTimings: WordTimings(
                on: value.readAloud.wordTimings.on, available: value.readAloud.wordTimings.available))
        chatTitles = value.chatTitles
        followUps = value.followUps
        chatTools.meetingTools = value.chatTools.meetingTools
        chatTools.todos = value.chatTools.todos
        chatTools.settings = value.chatTools.settings
        chatTools.skills = value.chatTools.skills
        chatTools.imageGeneration = value.chatTools.imageGeneration
        chatTools.audioGeneration = value.chatTools.audioGeneration
        chatTools.resultViews = value.chatTools.resultViews
        chatTools.artifacts = value.chatTools.artifacts
        chatTools.webSearch = value.chatTools.webSearch
        chatTools.appleNotes = value.chatTools.appleNotes
        chatTools.appleCalendar = value.chatTools.appleCalendar
        chatTools.disabledMcpTools = value.chatTools.disabledMcpTools
    }
}

extension DefaultModelsChange {
    var bindings: Bindings.DefaultModelsChange {
        switch self {
        case .setChatModel(let key): .setChatModel(key: key)
        case .setAnalyzeModel(let key): .setAnalyzeModel(key: key)
        case .setTranscriptionModel(let model): .setTranscriptionModel(model: model?.bindings)
        case .setImageModel(let model): .setImageModel(model: model?.bindings)
        case .setReadAloudEngine(let engine): .setReadAloudEngine(engine: engine.bindings)
        case .setReadAloudVoice(let voice): .setReadAloudVoice(voice: voice)
        case .setReadAloudWordTimings(let on): .setReadAloudWordTimings(on: on)
        case .setChatTitles(let on): .setChatTitles(on: on)
        case .setFollowUps(let on): .setFollowUps(on: on)
        case .setChatTool(let tool, let on): .setChatTool(tool: tool.bindings, on: on)
        case .setMcpTools(let keys, let on): .setMcpTools(keys: keys, on: on)
        }
    }
}

// MARK: Notifications

extension NotificationKind {
    init(_ value: Bindings.NotificationKind) {
        switch value {
        case .meetingReminders: self = .meetingReminders
        case .detectedCalls: self = .detectedCalls
        case .recordingReady: self = .recordingReady
        case .hexImports: self = .hexImports
        case .modelDownloads: self = .modelDownloads
        case .chatReplies: self = .chatReplies
        case .todoReminders: self = .todoReminders
        case .dictations: self = .dictations
        case .routineResults: self = .routineResults
        }
    }

    var bindings: Bindings.NotificationKind {
        switch self {
        case .meetingReminders: .meetingReminders
        case .detectedCalls: .detectedCalls
        case .recordingReady: .recordingReady
        case .hexImports: .hexImports
        case .modelDownloads: .modelDownloads
        case .chatReplies: .chatReplies
        case .todoReminders: .todoReminders
        case .dictations: .dictations
        case .routineResults: .routineResults
        }
    }
}

extension NotificationSettings {
    init(_ value: Bindings.NotificationSettings) {
        let p = value.prefs
        self.init(
            prefs: NotificationPrefs(
                on: [
                    .meetingReminders: p.meetingReminders, .detectedCalls: p.detectedCalls,
                    .recordingReady: p.recordingReady, .hexImports: p.hexImports,
                    .modelDownloads: p.modelDownloads, .chatReplies: p.chatReplies,
                    .todoReminders: p.todoReminders, .dictations: p.dictations,
                    .routineResults: p.routineResults,
                ],
                meetingLeadMinutes: Int(p.meetingLeadMinutes)
            ),
            kinds: value.kinds.filter(\.available).map { NotificationKind($0.kind) },
            meetingLeadMinutesOptions: value.meetingLeadMinutesOptions.map(Int.init)
        )
    }
}

extension NotificationsChange {
    var bindings: Bindings.NotificationsChange {
        switch self {
        case .setKind(let kind, let on): .setKind(kind: kind.bindings, on: on)
        case .setMeetingLeadMinutes(let minutes): .setMeetingLeadMinutes(minutes: UInt32(clamping: minutes))
        }
    }
}

// MARK: Integrations

extension IntegrationKind {
    init(_ value: Bindings.IntegrationKind) {
        switch value {
        case .appleIntelligence: self = .appleIntelligence
        case .calendar: self = .calendar
        case .reminders: self = .reminders
        case .appleNotes: self = .appleNotes
        case .spotlight: self = .spotlight
        case .hex: self = .hex
        }
    }

    var bindings: Bindings.IntegrationKind {
        switch self {
        case .appleIntelligence: .appleIntelligence
        case .calendar: .calendar
        case .reminders: .reminders
        case .appleNotes: .appleNotes
        case .spotlight: .spotlight
        case .hex: .hex
        }
    }
}

extension IntegrationSetting {
    init(_ value: Bindings.IntegrationSetting) {
        self.init(enabled: value.enabled, since: value.since.map(Date.init(unixMs:)), listId: value.listId)
    }
}

extension IntegrationChange {
    var bindings: Bindings.IntegrationChange {
        switch self {
        case .setEnabled(let on): .setEnabled(on: on)
        case .setListId(let id): .setListId(listId: id)
        }
    }
}

// MARK: Engine, Apple Intelligence

extension EngineSettings {
    init(_ value: Bindings.EngineSettings) {
        self.init(
            idleMinutes: Int(value.idleMinutes),
            memoryMarginMib: Int(value.memoryMarginMib),
            cacheRamMib: Int(value.cacheRamMib),
            modelsMax: Int(value.modelsMax),
            idleMinutesOptions: value.idleMinutesOptions.map(Int.init),
            memoryMarginMibOptions: value.memoryMarginMibOptions.map(Int.init),
            cacheRamMibOptions: value.cacheRamMibOptions.map(Int.init),
            modelsMaxOptions: value.modelsMaxOptions.map(Int.init),
            restartPending: value.restartPending
        )
    }
}

extension EngineChange {
    var bindings: Bindings.EngineChange {
        switch self {
        case .setIdleMinutes(let minutes): .setIdleMinutes(minutes: UInt64(max(0, minutes)))
        case .setMemoryMarginMib(let mib): .setMemoryMarginMib(mib: UInt32(clamping: mib))
        case .setCacheRamMib(let mib): .setCacheRamMib(mib: UInt32(clamping: mib))
        case .setModelsMax(let count): .setModelsMax(count: UInt32(clamping: count))
        }
    }
}

extension OnDeviceAvailability {
    init(_ value: Bindings.AppleAvailability) {
        switch value {
        case .available: self = .available
        case .deviceNotEligible: self = .deviceNotEligible
        case .appleIntelligenceOff: self = .appleIntelligenceOff
        case .modelNotReady: self = .modelNotReady
        case .unsupportedSystem: self = .unsupportedSystem
        case .unknown: self = .unknown
        }
    }
}

// MARK: Providers

extension ProviderSettings {
    init(_ value: Bindings.ProviderSettings) {
        self.init(
            providers: value.providers.map(ProviderSetting.init), servers: value.servers.map(ProviderSetting.init))
    }
}

extension ProviderSetting {
    init(_ value: Bindings.ProviderSetting) {
        self.init(
            provider: value.provider,
            kind: ProviderKind(value.kind),
            title: value.title,
            logo: value.logo,
            host: value.host,
            serverApp: value.serverApp,
            knownServer: value.knownServer,
            saved: value.saved,
            active: value.active,
            apiKey: value.apiKey,
            baseUrl: value.baseUrl,
            defaultBaseUrl: value.defaultBaseUrl,
            needsKey: value.needsKey,
            testable: value.testable,
            browseUrl: value.browseUrl.flatMap(URL.init(string:)),
            keysUrl: value.keysUrl.flatMap(URL.init(string:)),
            status: ProviderStatus(value.status),
            check: value.check.map(ConnectionCheck.init),
            models: value.models.map(ProviderModel.init)
        )
    }
}

extension ProviderKind {
    init(_ value: Bindings.ProviderKind) {
        switch value {
        case .cloud: self = .cloud
        case .server: self = .server
        case .onDevice: self = .onDevice
        }
    }
}

extension ProviderStatus {
    init(_ value: Bindings.ProviderStatus) {
        switch value {
        case .off: self = .off
        case .needsKey: self = .needsKey
        case .needsBaseUrl: self = .needsBaseUrl
        case .cantConnect: self = .cantConnect
        case .on: self = .on
        case .notRunning: self = .notRunning
        case .models(let count): self = .models(count: Int(count))
        case .unchecked: self = .unchecked
        }
    }
}

extension ConnectionCheck {
    init(_ value: Bindings.ConnectionCheck) {
        self.init(
            ok: value.ok, at: Date(unixMs: value.at), models: value.models.map(Int.init),
            failure: value.failure.map(ConnectionFailure.init))
    }
}

extension ConnectionFailure {
    init(_ value: Bindings.ConnectionFailure) {
        switch value {
        case .unauthorized: self = .unauthorized
        case .forbidden: self = .forbidden
        case .notFound: self = .notFound
        case .network(let baseUrl): self = .network(baseUrl: baseUrl)
        case .other(let message): self = .other(message: message)
        }
    }
}

extension ProviderModel {
    init(_ value: Bindings.ProviderModel) {
        self.init(
            id: value.id,
            name: value.name,
            displayName: value.displayName,
            capabilities: ShownCapabilities(value.capabilities),
            corrections: value.corrections.map(CapabilityToggle.init)
        )
    }
}

extension ProviderChange {
    var bindings: Bindings.ProviderChange {
        switch self {
        case .setActive(let provider, let on): .setActive(provider: provider, on: on)
        case .setApiKey(let provider, let key): .setApiKey(provider: provider, key: key)
        case .setBaseUrl(let provider, let url): .setBaseUrl(provider: provider, url: url)
        case .setServerApp(let provider, let app): .setServerApp(provider: provider, app: app)
        case .addModel(let provider, let model): .addModel(provider: provider, model: model)
        case .removeModel(let provider, let model): .removeModel(provider: provider, model: model)
        case .renameModel(let provider, let model, let name):
            .renameModel(provider: provider, model: model, name: name)
        case .setModelOverride(let provider, let model, let capability, let value):
            .setModelOverride(provider: provider, model: model, capability: capability.bindings, value: value)
        case .setModelPrice(let provider, let model, let input, let output, let perMinute):
            .setModelPrice(
                provider: provider, model: model, inputPer1m: input, outputPer1m: output, perMinute: perMinute)
        }
    }
}

extension AddServerOutcome {
    init(_ value: Bindings.AddServerOutcome) {
        switch value {
        case .saved(let provider): self = .saved(provider: provider)
        case .invalid: self = .invalid
        case .needsHttps: self = .needsHttps
        case .noAnswer(let baseUrl): self = .noAnswer(baseUrl: baseUrl)
        }
    }
}

// MARK: Default sets

extension OnDeviceSet {
    init(_ value: Bindings.OnDeviceSet) {
        switch value {
        case .western: self = .western
        case .indic: self = .indic
        }
    }

    var bindings: Bindings.OnDeviceSet {
        switch self {
        case .western: .western
        case .indic: .indic
        }
    }
}

extension SetGroup {
    init(_ value: Bindings.SetGroup) {
        switch value {
        case .cloud: self = .cloud
        case .local: self = .local
        case .onDevice: self = .onDevice
        }
    }
}

extension DefaultSetRow {
    init(_ value: Bindings.DefaultSetRow) {
        self.init(
            provider: value.provider, title: value.title, set: value.set.map(OnDeviceSet.init),
            group: SetGroup(value.group), needsKey: value.needsKey, inUse: value.inUse,
            needsDownload: value.needsDownload, chat: value.chat, transcription: value.transcription,
            readAloud: value.readAloud, images: value.images)
    }
}

extension DefaultSetReview {
    init(_ value: Bindings.DefaultSetReview) {
        self.init(
            jobs: value.jobs.map { job in
                JobReview(
                    job: ModelChoiceJob(job.job), model: job.model, name: job.name, gone: job.gone,
                    options: job.options.map { JobOption(id: $0.id, name: $0.name) })
            })
    }
}

extension JobChoice {
    var bindings: Bindings.JobChoice { .init(job: job.bindings, model: model) }
}

// MARK: Storage

extension RetentionClass {
    init(_ value: Bindings.RetentionClass) {
        switch value {
        case .meetings: self = .meetings
        case .recordings: self = .recordings
        case .chats: self = .chats
        case .images: self = .images
        case .dictations: self = .dictations
        }
    }

    var bindings: Bindings.RetentionClass {
        switch self {
        case .meetings: .meetings
        case .recordings: .recordings
        case .chats: .chats
        case .images: .images
        case .dictations: .dictations
        }
    }
}

extension StorageSettings {
    init(_ value: Bindings.StorageSettings) {
        self.init()
        dataFolder = value.dataFolder
        retention = value.retention.map {
            RetentionRow(
                retentionClass: RetentionClass($0.class), days: $0.days.map(Int.init), count: Int($0.count),
                bytes: $0.bytes.map(Int.init), shorterDays: $0.shorterDays.map(Int.init))
        }
        retentionDaysOptions = value.retentionDaysOptions.map(Int.init)
        databaseBytes = Int(value.databaseBytes)
        cacheBytes = Int(value.cacheBytes)
        modelsBytes = Int(value.modelsBytes)
        totalBytes = Int(value.totalBytes)
        index = value.index.map {
            IndexRow(
                meetings: $0.meetings, indexed: Int($0.indexed), total: Int($0.total), pieces: Int($0.pieces),
                synced: $0.synced)
        }
    }
}

extension StorageChange {
    var bindings: Bindings.StorageChange {
        switch self {
        case .setRetention(let retentionClass, let days):
            .setRetention(class: retentionClass.bindings, days: days.map { UInt32(clamping: $0) })
        }
    }
}

extension ProviderScan {
    var bindings: Bindings.ProviderScan {
        switch self {
        case .none: .none
        case .saved: .saved
        case .thisDevice: .thisDevice
        }
    }
}
