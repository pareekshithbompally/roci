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

    // T1: "Suggestions" is the inverse of the stored hideStartCards, and Off empties the page.
    @Test func suggestionsSwitchSendsItsInverse() async throws {
        let client = MockClient.demo()
        let model = GeneralSettingsViewModel(client: client, system: PreviewSystemServices())
        #expect(try await !client.getStartPage().cards.isEmpty)
        await model.setShowStartCards(false)
        #expect(client.state.general.hideStartCards)
        #expect(try await client.getStartPage().cards.isEmpty)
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

    // T1: looking at a server that was only found adds it, or its switch does nothing.
    @Test func aFoundServerIsAddedByItsSwitch() async throws {
        let client = MockClient.demo()
        let model = ProvidersViewModel(client: client)
        await model.load()
        let found = try #require(model.settings.servers.first { !$0.saved })
        #expect(!client.state.calls.contains("addLocalServer"))
        await model.setEnabled(true, for: found.provider)
        #expect(model.row(found.provider)?.saved == true && model.row(found.provider)?.active == true)
    }

    // T1: a test shows the old result before the new one, or one that ends stops another's Checking….
    @Test func aTestIsShownUntilItsOwnResultIsRead() async throws {
        let client = MockClient.demo()
        let model = ProvidersViewModel(client: client)
        await model.load()
        client.update {
            $0.delays = ["testProvider": .milliseconds(20), "listProviderSettings": .milliseconds(20)]
            $0.connectionChecks["mistral"] = ConnectionCheck(ok: true, at: Date(), models: 3)
        }
        let quick = Task { await model.test("mistral") }
        while !client.state.calls.contains("testProvider") { await Task.yield() }
        client.update { $0.delays["testProvider"] = .seconds(60) }
        let slow = Task { await model.test("openai") }
        while model.testing.contains("mistral") { await Task.yield() }
        #expect(model.row("mistral")?.check?.models == 3)
        #expect(model.testing == ["openai"])
        slow.cancel()
        await quick.value
        await slow.value
        #expect(model.testing.isEmpty)
    }

    // T1: a provider without a key is asked all the same, and the page says it no longer exists.
    @Test func aProviderWithoutItsKeyIsNotAsked() async {
        let client = MockClient.demo()
        let model = ProvidersViewModel(client: client)
        await model.load()
        await model.test("groq")
        #expect(model.saving.failure != nil)
        await model.loadOffered("groq")
        #expect(model.offeredFailure != nil && !client.state.calls.contains("testProvider"))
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
