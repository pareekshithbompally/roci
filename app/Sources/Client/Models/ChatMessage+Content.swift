import Foundation

extension ChatMessage {
    /// Whether the user wrote it (the backend stores replies as `model`).
    public var isUser: Bool { role == "user" }

    /// The message's parts, in order.
    public var parts: [ChatPart] { ChatPart.parse(data: data).parts }

    /// Follow-up suggestions the backend added to the last reply.
    public var suggestions: [String] {
        ChatPart.parse(data: data).metadata["suggestions"] as? [String] ?? []
    }

    /// The reply is an error message, not an answer.
    public var isErrorReply: Bool {
        ChatPart.parse(data: data).metadata["isError"] as? Bool ?? false
    }

    /// Input and output tokens, when the reply recorded them.
    public var usage: (input: Int?, output: Int?) {
        let usage = ChatPart.parse(data: data).metadata["usage"] as? [String: Any]
        return (usage?["inputTokens"] as? Int, usage?["outputTokens"] as? Int)
    }
}
