import Client
import Foundation
import Observation

/// Settings › Default Models: provider default sets, and the model each job uses (chat, summaries, transcription, read
/// aloud and its voice, images). Rust owns each value, each set and whether it is in use; every change is one typed
/// `DefaultModelsChange`, or applying a set.
@Observable @MainActor
public final class DefaultModelsViewModel {
    /// A provider-and-model pair, as transcription and images are saved.
    public typealias SpeechKey = ModelRef

    public private(set) var chatChoices = ModelChoices(groups: [])
    public private(set) var imageChoices = ModelChoices(groups: [])
    public private(set) var speakChoices = ModelChoices(groups: [])
    public private(set) var speechChoices: [SpeechModelOption] = []
    public private(set) var voices: [Voice] = []
    public private(set) var sets: [DefaultSetRow] = []
    /// The open set page's jobs, for the set with this id; nil while it loads.
    public private(set) var review: (set: String, jobs: [JobReview])?
    public private(set) var models = DefaultModels()
    /// The set being applied.
    public private(set) var applying: String?
    public private(set) var playing = false
    /// The last failed load or save, shown under the pane's header.
    public let saving = SaveTracker()

    private let client: any BackendClient
    private let system: any SystemServices
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
    }

    public var chatModel: String { models.chatModel }
    /// Empty: summaries use the chat model.
    public var summaryModel: String { models.analyzeModel }
    public var speech: SpeechKey? { models.transcription }
    /// The speech model's name; nil when none is chosen.
    public var speechName: String? {
        guard let speech else { return nil }
        return speechChoices.first { $0.provider == speech.provider && $0.model == speech.model }?.label ?? speech.model
    }
    public var image: SpeechKey? { models.image }
    public var titles: Bool { models.chatTitles }
    public var followUps: Bool { models.followUps }
    public var readAloudEngine: ReadAloudEngine { models.readAloud.engine }
    /// Highlight each word, shown off while it can't run (Rust says whether a model can do it).
    public var wordTimings: Bool { models.readAloud.wordTimings.on && wordTimingsAvailable }
    public var wordTimingsAvailable: Bool { models.readAloud.wordTimings.available }
    /// The voice shown: the saved one, else the engine's first (its default).
    public var voice: String? { models.readAloud.voice ?? voices.first?.id }

    public func load() async {
        follow()
        // Choices and values arrive together, so no picker shows a value its menu doesn't have yet.
        await saving.load {
            async let chat = client.listModelChoices(.chat)
            async let image = client.listModelChoices(.image)
            async let speak = client.listModelChoices(.speak)
            async let speech = client.listSpeechModels()
            async let sets = client.listDefaultSets()
            async let saved = client.getDefaultModels()
            models = try await saved
            chatChoices = (try? await chat) ?? chatChoices
            imageChoices = (try? await image) ?? imageChoices
            speakChoices = (try? await speak) ?? speakChoices
            speechChoices = (try? await speech) ?? speechChoices
            self.sets = (try? await sets) ?? []
            voices = (try? await client.listVoices(engine: models.readAloud.engine)) ?? []
        }
    }

    /// The speech model and those to choose from, alone: what the composer's mic offers.
    public func loadSpeech() async {
        follow()
        models = (try? await client.getDefaultModels()) ?? models
        await reloadSpeech()
    }

    /// Follows the speech model as it is chosen elsewhere (the menu bar), and a chosen one's download to its end.
    private func follow() {
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                guard let self else { return }
                switch event {
                case .settingChanged(.transcriptionModel), .settingChanged(.transcriptionProvider):
                    if let saved = try? await client.getDefaultModels() { models.transcription = saved.transcription }
                case .modelDownloadFinished: await reloadSpeech()
                default: break
                }
            }
        }
    }

    /// A speech model chosen while it still needed a step; it becomes the transcription model once it's ready.
    private var pendingSpeech: ModelRef?

    public func choose(onceReady choice: ModelRef?) {
        pendingSpeech = choice
    }

    /// The speech models again, after a download or an access change; a model chosen before it was ready is used now.
    public func reloadSpeech() async {
        guard let speech = try? await client.listSpeechModels() else { return }
        speechChoices = speech
        if let saved = try? await client.getDefaultModels() {
            models.readAloud.wordTimings = saved.readAloud.wordTimings
        }
        if let pending = pendingSpeech,
            speech.contains(where: { $0.provider == pending.provider && $0.model == pending.model && $0.ready })
        {
            await setSpeech(pending)
        }
    }

    /// Runs a speech model's step: Speech Recognition access (System Settings once it was refused). Downloads run in
    /// On this device's model, which reports their progress.
    public func allowSpeechRecognition() async {
        let granted = (try? await client.requestAppleSpeechAccess()) ?? false
        if !granted { system.openSettings(.speechRecognition) }
        await reloadSpeech()
    }

    /// Apple's speech model for the spoken language is downloading.
    public private(set) var isDownloadingSpeechLanguage = false

    /// Downloads Apple's speech model for the spoken language, then uses it if it was the one chosen.
    public func downloadSpeechLanguage() async {
        guard !isDownloadingSpeechLanguage else { return }
        isDownloadingSpeechLanguage = true
        defer { isDownloadingSpeechLanguage = false }
        if await saving.run({ try await client.prepareAppleSpeech() }) { await reloadSpeech() }
    }

    public func setChatModel(_ value: String) async {
        models.chatModel = value
        await save(.setChatModel(value))
    }

    public func setSummaryModel(_ value: String) async {
        models.analyzeModel = value
        await save(.setAnalyzeModel(value))
    }

    public func setSpeech(_ key: SpeechKey?) async {
        pendingSpeech = nil
        models.transcription = key
        await save(.setTranscriptionModel(key))
    }

    public func setImage(_ key: SpeechKey?) async {
        models.image = key
        await save(.setImageModel(key))
    }

    public func setTitles(_ on: Bool) async {
        models.chatTitles = on
        await save(.setChatTitles(on))
    }

    public func setFollowUps(_ on: Bool) async {
        models.followUps = on
        await save(.setFollowUps(on))
    }

    /// A new engine speaks in its own default voice.
    public func setReadAloudEngine(_ engine: ReadAloudEngine) async {
        models.readAloud.engine = engine
        models.readAloud.voice = nil
        await save(.setReadAloudEngine(engine))
        voices = (try? await client.listVoices(engine: engine)) ?? []
    }

    /// The engine's first voice is its default: choosing it clears the saved one.
    public func setVoice(_ id: String?) async {
        let voice = id == voices.first?.id ? nil : id
        models.readAloud.voice = voice
        await save(.setReadAloudVoice(voice))
    }

    public func setWordTimings(_ on: Bool) async {
        models.readAloud.wordTimings.on = on
        await save(.setReadAloudWordTimings(on))
    }

    /// Plays the sample in the chosen engine and voice; pressing again stops it.
    public func playSample() async {
        if playing {
            client.stopSpeech()
            playing = false
            return
        }
        playing = true
        await saving.run { try await client.speakSample(engine: readAloudEngine, voice: models.readAloud.voice) }
        playing = false
    }

    /// A set's page: its jobs, a cloud provider's from its live list (a set waiting on a key has none to show).
    public func review(_ set: DefaultSetRow, title: String) async {
        guard !set.needsKey else { return }
        review = nil
        await saving.run(failing: nil) {
            do {
                review = (set.id, try await client.reviewDefaultSet(provider: set.provider, set: set.set).jobs)
            } catch let error as ClientError where error.code == .network {
                throw SetFailure(String(localized: "Couldn’t reach \(title). Check the key and your connection."))
            }
        }
    }

    /// A cloud set's API key; the set's page then loads its models.
    public func setKey(_ key: String, for set: DefaultSetRow) async {
        guard !key.isEmpty else { return }
        if await saving.run({ try await client.updateProviders(.setApiKey(provider: set.provider, key: key)) }) {
            sets = (try? await client.listDefaultSets()) ?? sets
        }
    }

    /// Applies a set with the user's `choices` in place of its defaults; the sentence for a failure names the provider
    /// (the set's title, as the row shows it).
    public func apply(_ set: DefaultSetRow, title: String, choices: [JobChoice]) async {
        guard applying == nil else { return }
        applying = set.id
        await saving.run(failing: nil) {
            do {
                try await client.applyDefaultSet(provider: set.provider, set: set.set, choices: choices)
            } catch let error as ClientError where error.code == .network {
                throw SetFailure(String(localized: "Couldn’t reach \(title). Nothing was changed."))
            } catch let error as ClientError where error.code == .notFound {
                throw SetFailure(String(localized: "Choose a chat model for \(title). Nothing was changed."))
            }
        }
        applying = nil
        await load()
    }

    private struct SetFailure: LocalizedError {
        let sentence: String
        init(_ sentence: String) { self.sentence = sentence }
        var errorDescription: String? { sentence }
    }

    /// A failed save shows its failure and puts the saved values back.
    private func save(_ change: DefaultModelsChange) async {
        if !(await saving.run { try await client.updateDefaultModels(change) }) {
            if let saved = try? await client.getDefaultModels() { models = saved }
        }
    }
}
