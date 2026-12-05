import Client
import Foundation
import Observation

/// Settings › Default Models: the model each job uses (chat, summaries, transcription, images), and chat's titles and
/// follow-ups. Rust owns each value; every change is one typed `DefaultModelsChange`.
@Observable @MainActor
public final class DefaultModelsViewModel {
    /// A provider-and-model pair, as transcription and images are saved.
    public typealias SpeechKey = ModelRef

    public private(set) var chatChoices: [ModelChoice] = []
    public private(set) var imageChoices: [ModelChoice] = []
    public private(set) var speechChoices: [SpeechModelOption] = []
    public private(set) var models = DefaultModels()
    /// The last failed save, shown under the pane's header.
    public let saving = SaveTracker()

    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    public var chatModel: String { models.chatModel }
    /// Empty: summaries use the chat model.
    public var summaryModel: String { models.analyzeModel }
    public var speech: SpeechKey? { models.transcription }
    public var image: SpeechKey? { models.image }
    public var titles: Bool { models.chatTitles }
    public var followUps: Bool { models.followUps }

    public func load() async {
        // Choices and values arrive together, so no picker shows a value its menu doesn't have yet.
        await saving.load {
            async let chat = client.listModelChoices(.chat)
            async let image = client.listModelChoices(.image)
            async let speech = client.listSpeechModels()
            async let saved = client.getDefaultModels()
            chatChoices = ((try? await chat)?.groups.flatMap(\.choices) ?? []).filter(\.ready)
            imageChoices = ((try? await image)?.groups.flatMap(\.choices) ?? []).filter(\.ready)
            speechChoices = (try? await speech) ?? []
            models = try await saved
        }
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

    private func save(_ change: DefaultModelsChange) async {
        await saving.run { try await client.updateDefaultModels(change) }
    }
}
