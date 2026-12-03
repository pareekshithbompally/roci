import Client
import Foundation
import Testing

@testable import Features

/// Chat end to end on the real backend (`LocalClient`), through `ChatViewModel`: streaming and a tool call. Runs only
/// when asked, since it needs a model: `LIVE_CHAT=local` (an on-device model in `LIVE_MODEL_DIR`, e.g. the Hugging
/// Face cache) or `LIVE_CHAT=openai` (a key in `OPENAI_API_KEY`).
@MainActor @Suite(.serialized, .enabled(if: ProcessInfo.processInfo.environment["LIVE_CHAT"] != nil))
struct LiveChatTests {
    private let environment = ProcessInfo.processInfo.environment

    private func startClient() async throws -> (LocalClient, URL) {
        let data = FileManager.default.temporaryDirectory.appending(path: "live-chat-\(UUID().uuidString)")
        let identity = AppIdentity(bundleId: "test.live", displayName: "LiveTests", urlScheme: "test", version: "0")
        var setup = BackendSetup(
            identity: identity, resources: Self.repo.appending(path: "crates/core/resources").path,
            llamaServer: nil, mcpCommand: nil)
        setup.appData = data.path
        setup.database = data.appending(path: "live.db").path
        setup.logs = data.appending(path: "logs").path
        return (try await LocalClient.start(config: setup, platform: PlatformServices()), data)
    }

    private static var repo: URL {
        URL(filePath: #filePath).deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent()
    }

    @Test(.timeLimit(.minutes(10))) func chatsWithAToolCall() async throws {
        let (client, data) = try await startClient()
        defer { try? FileManager.default.removeItem(at: data) }
        try await client.setSetting("chatTitles", value: "false")
        try await client.setSetting("followUps", value: "false")
        // A meeting for the tool to find.
        _ = try await client.importMeeting(
            ImportInput(title: "Budget review", transcript: "We agreed the Q3 marketing budget is 40,000 euros."))

        switch environment["LIVE_CHAT"] {
        case "openai":
            let key = try #require(environment["OPENAI_API_KEY"])
            try await client.saveProvider(ProviderInput(provider: "openai", active: true))
            try await client.setApiKey(provider: "openai", apiKey: key)
            try await client.writeSetting(.chatModel, "openai::gpt-4.1-mini")
        default:
            let dir = try #require(environment["LIVE_MODEL_DIR"])
            #expect(try await client.setModelDirectory(dir))
            let models = try await client.listLocalModels().filter { $0.installed && $0.kind == "chat" }
            print("installed chat models:", models.map(\.id))
            let choices = try await client.listModelChoices(.chat)
            let ready = choices.groups.flatMap(\.choices).filter(\.ready)
            print("ready chat choices:", ready.map(\.value), "needs setup:", choices.needsSetup.map(\.value))
            let local = try #require(ready.first { $0.provider != "openai" })
            try await client.writeSetting(.chatModel, local.value)
        }

        let chat = ChatViewModel(client: client)
        await chat.start()
        chat.draft = "Use the find tool to search my meetings for the marketing budget, then tell me the amount."
        chat.send()
        while chat.isStreaming { try await Task.sleep(for: .milliseconds(50)) }
        chat.stop()

        let reply = try #require(chat.turns.last)
        print("reply:", reply.text)
        for call in reply.toolCalls {
            print("tool:", call.name, call.inputJson, "error:", call.output?.isError ?? true)
            if call.output?.isError != false { print("  output:", call.output?.content.prefix(300) ?? "none") }
        }
        print("failure:", String(describing: chat.failure))
        #expect(chat.failure == nil)
        #expect(!reply.isUser && !reply.text.isEmpty)
        #expect(reply.toolCalls.contains { $0.name == "find" && $0.output?.isError == false })
        #expect(reply.text.contains("40"))
        await client.shutdown()
    }

    /// Every tool call the stream starts must finish before the reply does (raw events, no view model).
    @Test(.timeLimit(.minutes(10))) func everyStartedToolCallFinishes() async throws {
        let (client, data) = try await startClient()
        defer { try? FileManager.default.removeItem(at: data) }
        try await client.setSetting("chatTitles", value: "false")
        try await client.setSetting("followUps", value: "false")
        _ = try await client.importMeeting(
            ImportInput(title: "Budget review", transcript: "We agreed the Q3 marketing budget is 40,000 euros."))
        let dir = try #require(environment["LIVE_MODEL_DIR"])
        _ = try await client.setModelDirectory(dir)
        let local = try #require(
            try await client.listModelChoices(.chat).groups.flatMap(\.choices).first(where: \.ready))
        try await client.writeSetting(.chatModel, local.value)
        let reply = try await client.streamChat(
            ChatInput(
                text: "Find my meeting about the marketing budget, read its notes, then tell me the amount.",
                mentionedMeetingIds: [], reasoningEffort: .providerDefault))
        var log: [String] = []
        var open: Set<String> = []
        for try await event in reply.events {
            switch event {
            case .toolCallStarted(let id, let name, let input):
                open.insert(id)
                log.append("started \(id) \(name) \(input)")
            case .toolCallFinished(let id, let name, let content, let isError, _):
                open.remove(id)
                log.append("finished \(id) \(name) error=\(isError) \(content.prefix(120))")
            case .finished(_, _, let text, _): log.append("finished reply: \(text.prefix(120))")
            default: break
            }
        }
        if !open.isEmpty {
            print(log.joined(separator: "\n"))
            let logs = data.appending(path: "logs/app.log")
            print((try? String(contentsOf: logs, encoding: .utf8))?.suffix(4000) ?? "no log")
        }
        #expect(open.isEmpty, "tool calls never finished: \(open)")
        await client.shutdown()
    }
}
