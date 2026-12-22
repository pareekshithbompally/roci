import Client
import Foundation
import Testing

@testable import Features

/// What the settings view models send; the rules behind each change are tested in Rust (docs/testing.md).
@MainActor @Suite struct SettingsViewModelTests {
    // T1: "Show tool activity" is the inverse of the stored hideToolCalls.
    @Test func toolActivitySwitchSendsItsInverse() async {
        let client = MockClient()
        let model = GeneralSettingsViewModel(client: client, system: PreviewSystemServices())
        await model.setShowToolActivity(false)
        #expect(client.state.general.hideToolCalls)
        await model.load()
        #expect(!model.showToolActivity)
    }

    // T2: a provider edit is one change; the screen reloads the rows Rust returns.
    @Test func providerEditsAreOneChangeEach() async {
        let client = MockClient()
        client.update {
            $0.providerSettings.providers = [ProviderSetting(provider: "openai", title: "OpenAI", saved: true)]
        }
        let model = ProvidersViewModel(client: client)
        await model.load()
        await model.setKey("sk-test", for: "openai")
        await model.addModels(["gpt-5"], to: "openai")
        #expect(model.row("openai")?.apiKey == "sk-test")
        #expect(model.row("openai")?.models.map(\.id) == ["gpt-5"])
        #expect(client.state.calls.filter { $0 == "updateProviders" }.count == 2)
    }

    // T3: Settings opens in the main window and leaves when another place is opened.
    @Test func settingsOpenInTheWindowAndLeave() {
        let model = ShellViewModel(client: MockClient(), appName: "App")
        model.openSettings(.providers)
        #expect(model.settings?.pane == .providers)
        model.closeSettings()
        #expect(model.settings == nil)
        model.openSettings()
        model.open(.agenda(.todos))
        #expect(model.settings == nil)
        #expect(model.destination == .agenda(.todos))
    }
}
