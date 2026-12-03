import Bindings
import Foundation

extension ChatInput {
    init(_ value: Bindings.ChatInput) {
        self.init(
            sessionId: value.sessionId,
            text: value.text,
            meetingId: value.meetingId,
            mentionedMeetingIds: value.mentionedMeetingIds,
            reasoningEffort: ReasoningEffort(value.reasoningEffort),
            modelFile: value.modelFile
        )
    }

    var bindings: Bindings.ChatInput {
        Bindings.ChatInput(
            sessionId: sessionId,
            text: text,
            meetingId: meetingId,
            mentionedMeetingIds: mentionedMeetingIds,
            reasoningEffort: reasoningEffort.bindings,
            modelFile: modelFile
        )
    }
}
