import Bindings
import Client
import Foundation

extension ChatInput {
    var bindings: Bindings.ChatInput {
        Bindings.ChatInput(
            sessionId: sessionId,
            text: text,
            meetingId: meetingId,
            references: references.map(\.bindings),
            reasoningEffort: reasoningEffort.bindings,
            modelFile: modelFile,
            attachments: attachments.map(\.bindings)
        )
    }
}
