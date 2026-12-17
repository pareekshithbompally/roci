import Foundation

public struct ChatInput: Sendable, Hashable {
    public var sessionId: String?
    public var text: String
    public var meetingId: String?
    public var mentionedMeetingIds: [String]
    public var mentionedEntityIds: [String]
    public var reasoningEffort: ReasoningEffort
    public var modelFile: String?
    public var attachments: [ChatAttachment]

    public init(
        sessionId: String? = nil,
        text: String,
        meetingId: String? = nil,
        mentionedMeetingIds: [String],
        mentionedEntityIds: [String] = [],
        reasoningEffort: ReasoningEffort,
        modelFile: String? = nil,
        attachments: [ChatAttachment] = []
    ) {
        self.sessionId = sessionId
        self.text = text
        self.meetingId = meetingId
        self.mentionedMeetingIds = mentionedMeetingIds
        self.mentionedEntityIds = mentionedEntityIds
        self.reasoningEffort = reasoningEffort
        self.modelFile = modelFile
        self.attachments = attachments
    }
}
