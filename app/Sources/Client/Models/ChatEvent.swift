/// One step of a streamed reply, in order. The stream ends after `finished`, `stopped` or `failed`, each sent once the
/// reply is saved and carrying the reply as the chat reloads it.
public enum ChatEvent: Sendable, Hashable {
    case textDelta(String)
    case reasoningDelta(String)
    /// A tool call started, or its result came: the call as the chat shows it.
    case toolCall(ToolCall)
    case sourcesFound([WebSource])
    case finished(ChatMessage, usage: TokenUsage)
    case stopped(ChatMessage)
    /// `message`: the saved reply (its work and its failure), when it was saved.
    case failed(ClientError, message: ChatMessage?)
}
