/// One step of a streamed reply, in order. `finished`, `stopped` and `failed` are sent once the reply is saved, carrying
/// the reply as the chat reloads it; a finished reply's stream then brings its `suggestions`, if it has any, and ends.
public enum ChatEvent: Sendable, Hashable {
    case textDelta(String)
    case reasoningDelta(String)
    /// A tool call started, or its result came: the call as the chat shows it.
    case toolCall(ToolCall)
    case sourcesFound([WebSource])
    /// The local model is loading before the reply can start. Live only: never saved.
    case progress(StreamProgress)
    /// The model began calling this tool; its arguments are still coming. Live only: the call follows as `toolCall`.
    case toolCallPreparing(String)
    case finished(ChatMessage)
    /// A finished reply's follow-up questions, saved with it.
    case suggestions(messageId: String, [String])
    case stopped(ChatMessage)
    /// `message`: the saved reply (its work and its failure), when it was saved.
    case failed(ClientError, message: ChatMessage?)
}
