import Client
import Foundation
import Observation

/// Settings › Default Models: the model each job uses (chat, summaries, transcription, images), and chat's titles and
/// follow-ups.
@Observable @MainActor
public final class DefaultModelsViewModel {
    public private(set) var chatChoices: [ModelChoice] = []
    public private(set) var imageChoices: [ModelChoice] = []
    public private(set) var speechChoices: [SpeechModelOption] = []
    public private(set) var chatModel = ""
    /// Empty: summaries use the chat model.
    public private(set) var summaryModel = ""
    public private(set) var speech: SpeechKey?
    public private(set) var image: SpeechKey?
    public private(set) var titles = true
    public private(set) var followUps = true
    public private(set) var failure: ClientError?

    /// A provider-and-model pair, as transcription and images are saved.
    public struct SpeechKey: Hashable, Sendable {
        public var provider: String
        public var model: String
    }

    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    public func load() async {
        chatChoices = (try? await client.listModelChoices(.chat))?.groups.flatMap(\.choices).filter(\.ready) ?? []
        imageChoices = (try? await client.listModelChoices(.image))?.groups.flatMap(\.choices).filter(\.ready) ?? []
        speechChoices = (try? await client.listSpeechModels()) ?? []
        chatModel = (try? await client.readSetting(.chatModel, as: String.self)) ?? ""
        summaryModel = (try? await client.readSetting(.analyzeModel, as: String.self)) ?? ""
        speech = await pair(.transcriptionProvider, .transcriptionModel)
        image = await pair(.imageProvider, .imageModel)
        titles = (try? await client.readSetting(.chatTitles, as: Bool.self)) != false
        followUps = (try? await client.readSetting(.followUps, as: Bool.self)) != false
    }

    public func setChatModel(_ value: String) async {
        chatModel = value
        await save { try await $0.writeSetting(.chatModel, value) }
    }

    public func setSummaryModel(_ value: String) async {
        summaryModel = value
        await save { try await $0.writeSetting(.analyzeModel, value) }
    }

    public func setSpeech(_ key: SpeechKey?) async {
        speech = key
        await save { client in
            try await client.writeSetting(.transcriptionProvider, key?.provider ?? "")
            try await client.writeSetting(.transcriptionModel, key?.model ?? "")
        }
    }

    public func setImage(_ key: SpeechKey?) async {
        image = key
        await save { client in
            try await client.writeSetting(.imageProvider, key?.provider ?? "")
            try await client.writeSetting(.imageModel, key?.model ?? "")
        }
    }

    public func setTitles(_ on: Bool) async {
        titles = on
        await save { try await $0.writeSetting(.chatTitles, on) }
    }

    public func setFollowUps(_ on: Bool) async {
        followUps = on
        await save { try await $0.writeSetting(.followUps, on) }
    }

    private func pair(_ provider: SettingKey, _ model: SettingKey) async -> SpeechKey? {
        guard let provider = try? await client.readSetting(provider, as: String.self), !provider.isEmpty else {
            return nil
        }
        return SpeechKey(provider: provider, model: (try? await client.readSetting(model, as: String.self)) ?? "")
    }

    private func save(_ write: (any BackendClient) async throws -> Void) async {
        do {
            try await write(client)
            failure = nil
        } catch let error as ClientError {
            failure = error
        } catch {}
    }
}
