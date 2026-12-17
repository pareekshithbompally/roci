/// A reply being streamed, under the ids its question and reply keep from the first event to the saved chat.
public struct ChatReply: Sendable {
    public let sessionId: String
    public let questionId: String
    public let replyId: String
    public let events: AsyncThrowingStream<ChatEvent, any Error>
    public let stop: @Sendable () -> Void

    public init(
        sessionId: String, questionId: String, replyId: String, events: AsyncThrowingStream<ChatEvent, any Error>,
        stop: @escaping @Sendable () -> Void
    ) {
        self.sessionId = sessionId
        self.questionId = questionId
        self.replyId = replyId
        self.events = events
        self.stop = stop
    }
}
