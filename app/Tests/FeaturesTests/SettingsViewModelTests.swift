import Client
import Foundation
import Testing

@testable import Features

@MainActor @Suite struct SettingsViewModelTests {
    @Test func transcribeIsOneChoiceOverTwoSettings() async {
        let client = MockClient()
        let model = GeneralSettingsViewModel(client: client)
        await model.setTranscribe(.live)
        #expect(client.state.settings["liveTranscription"] == "true")
        #expect(client.state.settings["autoTranscribe"] == "true")
        await model.setTranscribe(.manual)
        #expect(client.state.settings["liveTranscription"] == "false")
        #expect(client.state.settings["autoTranscribe"] == "false")
        await model.load()
        #expect(model.transcribe == .manual)
    }

    @Test func toolActivityIsSavedInverted() async {
        let client = MockClient()
        let model = GeneralSettingsViewModel(client: client)
        await model.setShowToolActivity(false)
        #expect(client.state.settings["hideToolCalls"] == "true")
    }

    @Test func importsKeepTheOldShape() async throws {
        let client = MockClient()
        let model = GeneralSettingsViewModel(client: client)
        await model.setImportsAtOnce(3)
        let saved = try #require(client.state.settings["jobProcessing"])
        #expect(saved.contains(#""mode":"parallel""#) && saved.contains(#""maxConcurrent":3"#))
    }

    @Test func aSavedKeyTurnsTheProviderOn() async {
        let client = MockClient()
        let model = ProvidersViewModel(client: client)
        let openai = ProviderCatalog.all[0]
        await model.load()
        #expect(model.status(of: openai) == .needsKey)
        model.key = "sk-test"
        await model.saveConnection(for: openai)
        #expect(model.status(of: openai) == .on)
        #expect(client.state.apiKeys["openai"] == "sk-test")
        await model.setEnabled(false, for: openai)
        #expect(model.status(of: openai) == .off)
    }

    @Test func addingAModelKeepsTheRestOfTheProviderData() async {
        let client = MockClient()
        client.update {
            $0.providers["openai"] = Provider(
                provider: "openai", active: true, data: #"{"settings":[{"key":"x"}],"models":[{"id":"a","name":"A"}]}"#,
                updatedAt: .now)
        }
        let model = ProvidersViewModel(client: client)
        let openai = ProviderCatalog.all[0]
        await model.load()
        await model.addModel("b", to: openai)
        #expect(model.modelIds(of: openai) == ["a", "b"])
        let data = client.state.providers["openai"]?.data ?? ""
        #expect(data.contains(#""settings""#) && data.contains(#""name":"A""#))
        await model.removeModel("a", from: openai)
        #expect(model.modelIds(of: openai) == ["b"])
    }

    @Test func speechIsSavedAsAProviderAndModel() async {
        let client = MockClient()
        let model = DefaultModelsViewModel(client: client)
        await model.setSpeech(.init(provider: "on-device", model: "whisper-small"))
        #expect(client.state.settings["transcriptionProvider"] == #""on-device""#)
        #expect(client.state.settings["transcriptionModel"] == #""whisper-small""#)
        await model.load()
        #expect(model.speech == .init(provider: "on-device", model: "whisper-small"))
    }

    @Test func settingsOpenInTheWindowAndLeave() {
        let model = ShellViewModel(client: MockClient(), appName: "App")
        model.openSettings(.providers)
        #expect(model.settings?.pane == .providers)
        model.closeSettings()
        #expect(model.settings == nil)
        model.openSettings()
        model.open(.todos)
        #expect(model.settings == nil)
        #expect(model.destination == .todos)
    }
}
