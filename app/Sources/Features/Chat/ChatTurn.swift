import Client
import Foundation
import UI

/// One message as the chat shows it.
public struct ChatTurn: Identifiable, Hashable, Sendable {
    public var id: String
    public var messageId: String?
    public var isUser: Bool
    /// What a routine's run was asked, not words of the user's.
    public var isRunTask = false
    /// The voice conversation it was said in.
    public var voice: String?
    public var parts: [ChatPart]
    /// The provider and model that wrote a reply, by id (nil while it streams).
    public var provider: String?
    public var model: String?
    public var usage: TokenUsage?
    /// What it cost, in USD; nil when its price is unknown.
    public var cost: Double?
    /// How fast the model wrote it, output tokens a second.
    public var tokensPerSecond: Double?
    /// How long it ran, in milliseconds.
    public var durationMs: Int?
    /// The reply spent its turn's tool calls: the chat offers to continue.
    public var callLimitReached = false
    /// The reply stopped at the model's output limit: the chat offers to continue.
    public var lengthLimitReached = false
    /// What the reply drew on, one entry each, grouped by kind (the saved message's; none while it streams).
    public var sources: [ReplySource] = []
    public var createdAt: Date
    public var suggestions: [String] = []
    /// When a reply that just streamed in began showing its follow-ups; nil on one opened as saved.
    public var suggestedAt: Date?
    /// The failure a reply ended with; its parts are what it did before.
    public var error: ClientError?
    public var isStreaming = false
    /// Since when a spoken reply's words are written and wait for the voice; nil before.
    public var voiceAwaitedAt: Date?

    /// The words, without tool calls or reasoning.
    public var text: String {
        parts.compactMap { if case .text(let text) = $0 { text } else { nil } }.joined()
    }

    /// The words to copy or save: a reply's without its links to passages, which open only here.
    public var plainText: String { savedText ?? PassageLink.strip(text) }
    /// Those words as Rust gives them with the saved message; nil for one not saved.
    private var savedText: String?

    /// Every document and picture sent with it.
    public var files: [AttachedFile] {
        parts.compactMap { if case .file(let file) = $0 { file } else { nil } }
    }

    /// The files it was sent with, those it names left out: a reference already shows them.
    var uploads: [AttachedFile] {
        let named = Set(references.map(\.sent.reference).filter { $0.kind == .file }.map(\.id))
        return files.filter { !named.contains($0.path) }
    }

    /// Everything it names, in its words or beside them.
    var references: [ShownReference] {
        parts.flatMap { part -> [ShownReference] in
            if case .references(let references) = part { references } else { [] }
        }
    }

    /// Its words with what they name as tokens in them.
    var words: TokenText {
        let placed = references.compactMap { shown in shown.sent.range.map { (shown.token, $0.bytes) } }
        return TokenText(text, tokens: placed)
    }

    /// Those named beside its words.
    var attached: [ShownReference] { references.filter { $0.sent.range == nil } }

    public var toolCalls: [ToolCall] {
        parts.compactMap { if case .tool(let call) = $0 { call } else { nil } }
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

    /// The same question as a new turn of its own.
    func copied() -> ChatTurn {
        ChatTurn(id: "question-\(UUID().uuidString)", isUser: true, parts: parts)
    }

    /// Takes on the saved message, keeping its identity on screen.
    mutating func apply(_ message: ChatMessage) {
        messageId = message.id
        isRunTask = message.isRunTask
        voice = message.voice
        parts = message.parts
        savedText = message.text
        provider = message.provider
        model = message.model
        usage = message.usage
        cost = message.cost
        tokensPerSecond = message.tokensPerSecond
        durationMs = message.durationMs
        callLimitReached = message.callLimitReached
        lengthLimitReached = message.lengthLimitReached
        sources = message.sources
        createdAt = message.createdAt
        suggestions = message.suggestions
        error = message.error
        isStreaming = false
    }
}
