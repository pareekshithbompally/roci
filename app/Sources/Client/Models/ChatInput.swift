import Foundation

public struct ChatInput: Sendable, Hashable {
    public var sessionId: String?
    public var text: String
    public var meetingId: String?
    public var references: [SentReference]
    public var reasoningEffort: ReasoningEffort
    public var modelFile: String?
    public var attachments: [ChatAttachment]

    public init(
        sessionId: String? = nil,
        text: String,
        meetingId: String? = nil,
        references: [SentReference] = [],
        reasoningEffort: ReasoningEffort,
        modelFile: String? = nil,
        attachments: [ChatAttachment] = []
    ) {
        self.sessionId = sessionId
        self.text = text
        self.meetingId = meetingId
        self.references = references
        self.reasoningEffort = reasoningEffort
        self.modelFile = modelFile
        self.attachments = attachments
    }
}
