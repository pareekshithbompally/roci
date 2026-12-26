import Bindings
import Client
import Foundation

extension IndexStats {
    init(_ value: Bindings.IndexStats) {
        self.init(
            indexedMeetings: Int(value.indexedMeetings),
            indexedChats: Int(value.indexedChats),
            transcriptPieces: Int(value.transcriptPieces),
            chatPieces: Int(value.chatPieces)
        )
    }
}
