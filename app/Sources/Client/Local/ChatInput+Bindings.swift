import Bindings
import Foundation

extension ChatInput {
    var bindings: Bindings.ChatInput {
        Bindings.ChatInput(
            sessionId: sessionId,
            text: text,
            meetingId: meetingId,
            mentionedMeetingIds: mentionedMeetingIds,
            mentionedEntityIds: mentionedEntityIds,
            reasoningEffort: reasoningEffort.bindings,
            modelFile: modelFile,
            attachments: attachments.map(\.bindings)
        )
    }
}
