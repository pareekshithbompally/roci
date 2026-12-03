import Bindings
import Foundation

extension MeetingHit {
    init(_ value: Bindings.SearchHit) {
        self.init(
            meetingId: value.meetingId,
            meetingTitle: value.meetingTitle,
            chunkText: value.chunkText,
            chunkType: value.chunkType,
            score: value.score,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
