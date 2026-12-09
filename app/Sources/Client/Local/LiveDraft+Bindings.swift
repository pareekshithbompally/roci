import Bindings
import Foundation

extension LiveDraft {
    init(_ value: Bindings.LiveDraft) {
        self.init(
            meetingId: value.meetingId, turns: value.turns.map(Turn.init), live: value.live, reason: value.reason,
            partial: value.partial.map(SidePartial.init))
    }
}
