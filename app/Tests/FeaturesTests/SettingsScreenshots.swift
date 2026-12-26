import AppKit
import Client
import Foundation
import SwiftUI
import Testing
import UI

@testable import Features

/// Light and dark pictures of each Settings pane on the demo backend, for review.
@MainActor @Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["ROCI_SCREENSHOTS"] != nil))
struct SettingsScreenshots {
    static let panes: [SettingsPane] = [
        .you, .providers, .defaultModels, .personalization, .mcp, .storage, .usage, .general, .notifications,
        .integrations, .shortcuts, .about,
    ]

    @Test func everyPane() async throws {
        let folder = URL(filePath: try #require(ProcessInfo.processInfo.environment["ROCI_SCREENSHOTS"]))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let settings = SettingsViewModel(client: MockClient.demo(), appName: "Roci")
        await settings.load()
        for pane in Self.panes {
            settings.pane = pane
            for scheme in [ColorScheme.light, .dark] {
                let name = "\(pane.rawValue)-\(scheme == .light ? "light" : "dark").png"
                try render(SettingsPaneView(model: settings), scheme: scheme, to: folder.appending(path: name))
            }
        }
    }

    /// A provider's page in each state, cloud and server.
    @Test func providerPages() async throws {
        let folder = URL(filePath: try #require(ProcessInfo.processInfo.environment["ROCI_SCREENSHOTS"]))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let model = ProvidersViewModel(client: MockClient.demo())
        await model.load()
        for scheme in [ColorScheme.light, .dark] {
            let end = scheme == .light ? "light.png" : "dark.png"
            for row in model.cloud {
                let page = CloudProviderView(model: model, provider: row.provider)
                try render(page, scheme: scheme, to: folder.appending(path: "provider-\(row.provider)-\(end)"))
            }
            for row in model.settings.servers {
                let page = ServerProviderView(model: model, provider: row.provider)
                let name = row.title.filter(\.isLetter).isEmpty ? "Other" : row.title.filter(\.isLetter)
                try render(page, scheme: scheme, to: folder.appending(path: "provider-\(name)-\(end)"))
            }
        }
    }

    /// The Voice page before its lists arrive, and one with a voice that didn't play.
    @Test func voicePageMoments() async throws {
        let folder = URL(filePath: try #require(ProcessInfo.processInfo.environment["ROCI_SCREENSHOTS"]))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let client = MockClient.demo()
        let settings = SettingsViewModel(client: client, appName: "Roci", pane: .defaultModels)
        await settings.load()
        let slow = MockClient.demo()
        slow.update { $0.delays["listVoices"] = .seconds(60) }
        let page = VoiceSettingsView(
            defaults: settings.defaultModels, voices: settings.voices, onDevice: settings.onDevice, addKey: { _ in })
        for (name, scheme) in [("light", ColorScheme.light), ("dark", .dark)] {
            let grok = MockState.demoVoiceEngine
            let loading = host(
                VoiceSettingsView(
                    defaults: settings.defaultModels, voices: VoicesViewModel(client: slow),
                    onDevice: settings.onDevice, addKey: { _ in }),
                scheme: scheme)
            // Its placeholders come after a moment, on the page's own task.
            try await Task.sleep(for: Motion.placeholderDelay * 3)
            try draw(loading, to: folder.appending(path: "voice-loading-\(name).png"))
            for model in settings.defaultModels.voiceMakers.all.flatMap(\.models) {
                await settings.voices.load(model.engine)
            }
            client.update { $0.failures["speakSample"] = ClientError(code: .provider, detail: "Limit reached") }
            await settings.voices.play(.init(engine: grok, voice: "altair"))
            try render(page, scheme: scheme, to: folder.appending(path: "voice-failed-\(name).png"))
        }
    }

    /// The Voice pages in every state they have.
    @Test func voicePages() async throws {
        let folder = URL(filePath: try #require(ProcessInfo.processInfo.environment["ROCI_SCREENSHOTS"]))
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        let grok = MockState.demoVoiceEngine
        let openai = ReadAloudEngine.model(id: "openai::tts-1")
        let states: [(name: String, change: @Sendable (inout MockState) -> Void)] = [
            ("normal", { _ in }),
            (
                "gone",
                {
                    $0.voices[grok]?.voices.removeAll { $0.id == "eve" }
                    $0.voices[grok]?.gone = Voice(id: "eve", name: "Eve")
                }
            ), ("offline", { $0.failures["refreshVoices"] = ClientError(code: .network, detail: "") }),
            (
                "typed",
                {
                    let typed = Voice(id: "my-voice", name: "my-voice", origin: .typed)
                    $0.voices[openai]?.voices.removeAll { $0.id == typed.id }
                    $0.voices[openai]?.voices.append(typed)
                    $0.defaultModels.readAloud = ReadAloud(engine: openai, voice: typed.id)
                }
            ),
        ]
        for state in states {
            let client = MockClient.demo()
            client.update(state.change)
            let settings = SettingsViewModel(client: client, appName: "Roci", pane: .defaultModels)
            await settings.load()
            // The pictures are taken before the pages' own loads can run.
            for model in settings.defaultModels.voiceMakers.all.flatMap(\.models) {
                // A failure is used up by one call.
                client.update(state.change)
                await settings.voices.load(model.engine)
            }
            let maker = try #require(
                settings.defaultModels.voiceMakers.find(client.state.defaultModels.readAloud.engine))
            let all = VoiceSettingsView(
                defaults: settings.defaultModels, voices: settings.voices, onDevice: settings.onDevice, addKey: { _ in }
            )
            let one = VoiceMakerView(maker: maker, defaults: settings.defaultModels, voices: settings.voices)
            let gemini = VoiceMakerView(
                maker: try #require(settings.defaultModels.voiceMakers.companies.first),
                defaults: settings.defaultModels, voices: settings.voices)
            let row = DefaultModelsSettingsView(
                model: settings.defaultModels, voices: settings.voices, onDevice: settings.onDevice,
                header: settings.pane.header(appName: settings.appName), openProvider: { _ in }
            ).pickYourOwn
            for scheme in [ColorScheme.light, .dark] {
                let end = "\(state.name)-\(scheme == .light ? "light" : "dark").png"
                try render(one, scheme: scheme, to: folder.appending(path: "voice-maker-\(end)"))
                try render(gemini, scheme: scheme, to: folder.appending(path: "voice-gemini-\(end)"))
                try render(row, scheme: scheme, to: folder.appending(path: "voice-row-\(end)"))
                try render(all, scheme: scheme, to: folder.appending(path: "voice-\(end)"))
                try render(
                    all, scheme: scheme, width: Layout.compactWidth, to: folder.appending(path: "voice-narrow-\(end)"))
            }
        }
    }

    private func render(
        _ view: some View, scheme: ColorScheme, width: CGFloat = Layout.previewPaneWidth, to url: URL
    ) throws {
        try draw(host(view, scheme: scheme, width: width), to: url)
    }

    private func host(
        _ view: some View, scheme: ColorScheme, width: CGFloat = Layout.previewPaneWidth
    ) -> NSView {
        // A pane's width, tall enough for its whole page.
        let size = NSSize(width: width, height: 1400)
        let host = NSHostingView(
            rootView: NavigationStack { view }
                .frame(width: size.width, height: size.height)
                .environment(\.colorScheme, scheme)
                .motionStill(true))
        host.appearance = NSAppearance(named: scheme == .light ? .aqua : .darkAqua)
        host.frame = NSRect(origin: .zero, size: size)
        host.layoutSubtreeIfNeeded()
        return host
    }

    private func draw(_ host: NSView, to url: URL) throws {
        RunLoop.main.run(until: Date().addingTimeInterval(0.8))
        let rep = try #require(host.bitmapImageRepForCachingDisplay(in: host.bounds))
        host.cacheDisplay(in: host.bounds, to: rep)
        try #require(rep.representation(using: .png, properties: [:])).write(to: url)
    }
}
