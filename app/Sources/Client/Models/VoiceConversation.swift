/// Where a voice conversation happens.
public struct ConversationInput: Sendable, Hashable {
    /// The chat it goes on in; nil starts a new one with the first question.
    public var sessionId: String?
    /// A new chat's meeting.
    public var meetingId: String?

    public init(sessionId: String? = nil, meetingId: String? = nil) {
        self.sessionId = sessionId
        self.meetingId = meetingId
    }
}

/// What starting a voice conversation came to.
public enum ConversationStart: Sendable {
    case started(VoiceConversation)
    /// The microphone permission is missing: not asked yet, or refused.
    case missingPermission(kind: PermissionKind, state: PermissionState)
}

/// An open voice conversation: what is heard of it, and what the user does to it.
public struct VoiceConversation: Sendable {
    /// What its messages are marked with (`ChatMessage.voice`).
    public let id: String
    /// Everything that happens in it, in order; `ended` is the last.
    public let events: AsyncStream<ConversationEvent>
    /// How loud whoever is speaking is, newest only.
    public let levels: AsyncStream<DictationLevels>
    public let setMuted: @Sendable (Bool) -> Void
    /// Ends it: what was heard is saved, then `ended` arrives.
    public let end: @Sendable () -> Void

    public init(
        id: String, events: AsyncStream<ConversationEvent>, levels: AsyncStream<DictationLevels>,
        setMuted: @escaping @Sendable (Bool) -> Void, end: @escaping @Sendable () -> Void
    ) {
        self.id = id
        self.events = events
        self.levels = levels
        self.setMuted = setMuted
        self.end = end
    }
}

/// What a voice conversation is doing.
public enum ConversationState: Sendable, Hashable, CaseIterable {
    case starting, listening, thinking, speaking
    /// A tool waits for an answer on screen.
    case needsApproval
    case ended
}

public enum ConversationEvent: Sendable, Hashable {
    case stateChanged(ConversationState)
    /// The user's words not answered yet, as they are heard; empty once they are asked.
    case wordsHeard(String)
    /// The question is in the chat, and its reply has begun.
    case asked(sessionId: String, questionId: String, replyId: String, text: String)
    /// A reply has words, and waits for the voice to say its first.
    case voiceAwaited(replyId: String)
    /// A reply as far as it has been heard.
    case replyHeard(replyId: String, text: String)
    case approvalNeeded(McpApprovalRequest)
    case approvalWithdrawn(callId: String)
    /// A reply is over, heard to its end or stopped: nothing more of it is said.
    case replyEnded(replyId: String)
    /// The chosen voice failed: a system voice speaks from here on.
    case voiceChanged
    /// It is over and saved. The error: why, when nobody ended it.
    case ended(ClientError?)
}
