import Foundation

/// A message as the chat shows it: the backend's reading of the stored message (one shape live and reloaded).
public struct ChatMessage: Sendable, Hashable, Identifiable {
    public var id: String
    /// `user` or `model`.
    public var role: String
    /// What a routine's run was asked, not words of the user's.
    public var isRunTask: Bool
    /// The voice conversation it was said in; nil for one typed or read.
    public var voice: String?
    /// The words, without thinking or tool calls.
    public var text: String
    public var parts: [ChatPart]
    public var provider: String?
    public var model: String?
    public var createdAt: Date
    /// The failure a reply ended with; its parts are what it did before.
    public var error: ClientError?
    /// Follow-up questions offered under the last reply.
    public var suggestions: [String]
    public var usage: TokenUsage?
    /// What the reply cost, in USD, as priced when it was written; nil when its price is unknown.
    public var cost: Double?
    /// How fast the model wrote the reply, output tokens a second; nil when it streamed too briefly to tell.
    public var tokensPerSecond: Double?
    /// How long the reply ran, from asking the model to its end, in milliseconds; nil on older replies.
    public var durationMs: Int?
    /// The reply spent its turn's tool calls and answered without the rest: the chat offers to continue.
    public var callLimitReached: Bool
    /// The reply stopped at the model's output limit: the chat offers to continue.
    public var lengthLimitReached: Bool
    /// What the reply drew on, one entry each, grouped by kind.
    public var sources: [ReplySource]

    /// `parts` nil: the text alone.
    public init(
        id: String,
        role: String,
        text: String,
        isRunTask: Bool = false,
        voice: String? = nil,
        parts: [ChatPart]? = nil,
        provider: String? = nil,
        model: String? = nil,
        createdAt: Date,
        error: ClientError? = nil,
        suggestions: [String] = [],
        usage: TokenUsage? = nil,
        cost: Double? = nil,
        tokensPerSecond: Double? = nil,
        durationMs: Int? = nil,
        callLimitReached: Bool = false,
        lengthLimitReached: Bool = false,
        sources: [ReplySource] = []
    ) {
        self.id = id
        self.role = role
        self.text = text
        self.isRunTask = isRunTask
        self.voice = voice
        self.parts = parts ?? (text.isEmpty ? [] : [.text(text)])
        self.provider = provider
        self.model = model
        self.createdAt = createdAt
        self.error = error
        self.suggestions = suggestions
        self.usage = usage
        self.cost = cost
        self.tokensPerSecond = tokensPerSecond
        self.durationMs = durationMs
        self.callLimitReached = callLimitReached
        self.lengthLimitReached = lengthLimitReached
        self.sources = sources
    }

    /// The model that wrote a reply; nil for a question, or a reply that doesn't say.
    public var writer: ModelRef? {
        guard !isUser, let provider, let model else { return nil }
        return ModelRef(provider: provider, model: model)
    }

    /// Whether the user wrote it (the backend stores replies as `model`).
    public var isUser: Bool { role == "user" }
}
