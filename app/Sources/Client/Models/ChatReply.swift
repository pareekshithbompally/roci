/// A reply being streamed, under the ids its question and reply keep from the first event to the saved chat.
public struct ChatReply: Sendable {
    public let sessionId: String
    public let questionId: String
    public let replyId: String
    /// What a reply that was joined had written, as events; empty for one asked for here.
    public let written: [ChatEvent]
    public let events: AsyncThrowingStream<ChatEvent, any Error>
    public let stop: @Sendable () -> Void

    public init(
        sessionId: String, questionId: String, replyId: String, written: [ChatEvent] = [],
        events: AsyncThrowingStream<ChatEvent, any Error>,
        stop: @escaping @Sendable () -> Void
    ) {
        self.sessionId = sessionId
        self.questionId = questionId
        self.replyId = replyId
        self.written = written
        self.events = events
        self.stop = stop
    }
}
