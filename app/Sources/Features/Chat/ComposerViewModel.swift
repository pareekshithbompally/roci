import Client
import Foundation
import Observation

/// What the composer shows about the chat's next reply, as Rust decides it: the + menu, Tools, the context ring.
@Observable @MainActor
public final class ComposerViewModel {
    public private(set) var tools: ChatToolsMenu?
    public private(set) var attach: AttachOptions?
    /// Nil until a reply has measured the window.
    public private(set) var usage: ChatUsage?
    /// The chat they are for; nil for a new chat.
    private var chatId: String?
    /// Counts loads, so an older load that answers late never replaces a newer one.
    private var loads = 0
    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    /// Reads all three for `chatId`'s next reply.
    public func load(chatId: String?) async {
        self.chatId = chatId
        loads += 1
        let load = loads
        async let tools = try? client.getChatTools(chatId: chatId)
        async let attach = try? client.getAttachOptions(chatId: chatId)
        async let usage = readUsage(chatId)
        let read = (await tools, await attach, await usage)
        guard load == loads else { return }
        (self.tools, self.attach, self.usage) = (read.0 ?? self.tools, read.1 ?? self.attach, read.2)
    }

    /// The context ring's figures; a new chat has none.
    private func readUsage(_ chatId: String?) async -> ChatUsage? {
        guard let chatId else { return nil }
        return try? await client.getChatUsage(chatId: chatId)
    }

    /// Turns `switches` on or off together, then reads back what Rust made of it.
    public func set(_ switches: [ToolSwitch], on: Bool) async {
        var mcpKeys: [String] = []
        for change in switches {
            switch change {
            case .builtIn(let tool): try? await client.updateDefaultModels(.setChatTool(tool, on: on))
            case .memory: _ = try? await client.updatePersonalization(.setMemoryEnabled(on))
            case .mcp(let key): mcpKeys.append(key)
            case .askBeforeRunning: _ = try? await client.updateMcp(.setAllowAllTools(!on))
            }
        }
        if !mcpKeys.isEmpty { try? await client.updateDefaultModels(.setMcpTools(keys: mcpKeys, on: on)) }
        await load(chatId: chatId)
    }
}

/// One switch in Tools, by the setting it writes.
public enum ToolSwitch: Sendable, Hashable {
    case builtIn(ChatTool)
    /// Personalization's Memory switch.
    case memory
    case mcp(key: String)
    case askBeforeRunning
}
