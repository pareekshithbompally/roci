/// One step of a streamed reply, in order. The stream ends after `finished`; a failure ends it by throwing
/// `ClientError`.
public enum ChatEvent: Sendable, Hashable {
    case textDelta(String)
    case reasoningDelta(String)
    case toolCallStarted(callId: String, toolName: String, inputJson: String)
    case toolCallFinished(callId: String, toolName: String, content: String, isError: Bool, resultJson: String)
    case sourcesFound([WebSource])
    case finished(sessionId: String, messageId: String, text: String, usage: TokenUsage)
}
