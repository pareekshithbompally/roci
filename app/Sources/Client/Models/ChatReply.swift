/// A reply being streamed. Iterate `events` to read it; cancelling the iterating task stops the reply and keeps what
/// was written. A failure ends the stream by throwing `ClientError`.
public struct ChatReply: Sendable {
    public let sessionId: String
    public let events: AsyncThrowingStream<ChatEvent, any Error>

    public init(sessionId: String, events: AsyncThrowingStream<ChatEvent, any Error>) {
        self.sessionId = sessionId
        self.events = events
    }
}
