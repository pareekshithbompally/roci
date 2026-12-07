import Client
import Foundation

/// One message as the chat shows it. `id` is its identity on screen and never changes; `messageId` is the backend's id,
/// known once the reply's stream opens, by which a saved message updates the turn in place.
public struct ChatTurn: Identifiable, Hashable, Sendable {
    public var id: String
    public var messageId: String?
    public var isUser: Bool
    public var parts: [ChatPart]
    /// The provider and model that wrote a reply, by id (nil while it streams).
    public var provider: String?
    public var model: String?
    public var usage: TokenUsage?
    public var createdAt: Date
    public var suggestions: [String] = []
    /// The failure a reply ended with; its parts are what it did before.
    public var error: String?
    public var isStreaming = false
    /// The meetings @-mentioned with it, as they are now; one missing was deleted.
    public var mentions: [Meeting] = []

    /// The words, without tool calls or reasoning.
    public var text: String {
        parts.compactMap { if case .text(let text) = $0 { text } else { nil } }.joined()
    }

    public var files: [AttachedFile] {
        parts.compactMap { if case .file(let file) = $0 { file } else { nil } }
    }

    public var sources: [WebSource] {
        parts.compactMap { if case .source(let source) = $0 { source } else { nil } }
    }

    public var toolCalls: [ToolCall] {
        parts.compactMap { if case .tool(let call) = $0 { call } else { nil } }
    }

    /// The meetings @-mentioned with it, by id.
    public var mentionIds: [String] {
        parts.flatMap { part -> [String] in if case .mentions(let ids) = part { ids } else { [] } }
    }

    init(_ message: ChatMessage) {
        self.init(id: message.id, isUser: message.isUser, parts: message.parts, createdAt: message.createdAt)
        apply(message)
    }

    init(id: String, isUser: Bool, parts: [ChatPart], createdAt: Date = Date()) {
        self.id = id
        self.isUser = isUser
        self.parts = parts
        self.createdAt = createdAt
    }

    /// Takes on the saved message, keeping its identity on screen and the meetings it resolved.
    mutating func apply(_ message: ChatMessage) {
        messageId = message.id
        parts = message.parts
        provider = message.provider
        model = message.model
        usage = message.usage
        createdAt = message.createdAt
        suggestions = message.suggestions
        error = message.error
        isStreaming = false
    }

    /// Adds a streamed delta to the last part of `kind`, or starts one.
    mutating func append(text: String, reasoning: Bool) {
        switch (parts.last, reasoning) {
        case (.text(let current)?, false): parts[parts.count - 1] = .text(current + text)
        case (.reasoning(let current)?, true): parts[parts.count - 1] = .reasoning(current + text)
        default: parts.append(reasoning ? .reasoning(text) : .text(text))
        }
    }

    mutating func update(_ call: ToolCall) {
        if let index = parts.firstIndex(where: {
            if case .tool(let existing) = $0 { existing.id == call.id } else { false }
        }) {
            parts[index] = .tool(call)
        } else {
            parts.append(.tool(call))
        }
    }
}
