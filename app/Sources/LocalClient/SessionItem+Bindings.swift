import Bindings
import Client

extension SessionItem {
    /// Nil for a row the backend sent with neither half filled.
    init?(_ value: Bindings.SessionItem) {
        if let meeting = value.meeting {
            self = .meeting(Meeting(meeting))
        } else if let chat = value.chat {
            self = .chat(ChatSummary(chat))
        } else {
            return nil
        }
    }
}
