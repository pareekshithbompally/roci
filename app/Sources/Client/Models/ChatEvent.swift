/// One step of a streamed reply, in order. `finished`, `stopped` and `failed` are sent once the reply is saved, carrying
/// the reply as the chat reloads it; a finished reply's stream then brings its `suggestions`, if it has any, and ends.
public enum ChatEvent: Sendable, Hashable {
    case textDelta(String)
    case reasoningDelta(String)
    /// A tool call started, or its result came: the call as the chat shows it.
    case toolCall(ToolCall)
    case sourcesFound([WebSource])
    /// Where the local model's load is, before the reply can start. Live only: never saved.
    case modelLoad(ModelLoad)
    /// The model began calling tool `name`; its arguments are still coming. Live only, until `toolCallPrepared(key)`.
    case toolCallPreparing(key: String, name: String, activity: ToolCall.Activity)
    /// The tool call `key` is fully written; it runs next as `toolCall`.
    case toolCallPrepared(key: String)
    /// A chat tool proposed a write: its card, answered with `answerApproval`.
    case proposed(ApprovalRequest)
    /// An MCP tool asks to run; unanswered, it is denied after the limit.
    case approvalNeeded(McpApprovalRequest)
    /// The approval `callId` is no longer waiting (its time ran out, or the reply stopped).
    case approvalWithdrawn(callId: String)
    case finished(ChatMessage)
    /// A finished reply's follow-up questions, saved with it.
    case suggestions(messageId: String, [String])
    case stopped(ChatMessage)
    /// `message`: the saved reply (its work and its failure), when it was saved.
    case failed(ClientError, message: ChatMessage?)
}
