import Bindings
import Foundation

extension HexMeetingDetail {
    init(_ value: Bindings.HexMeetingDetail) {
        self.init(
            meeting: HexMeeting(value.meeting),
            notes: value.notes.map { HexNotes($0) },
            entries: value.entries.map(HexEntry.init)
        )
    }
}
