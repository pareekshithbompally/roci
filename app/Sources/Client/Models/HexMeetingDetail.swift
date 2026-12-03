import Foundation

public struct HexMeetingDetail: Sendable, Hashable {
    public var meeting: HexMeeting
    public var notes: HexNotes?
    public var entries: [HexEntry]

    public init(
        meeting: HexMeeting,
        notes: HexNotes? = nil,
        entries: [HexEntry]
    ) {
        self.meeting = meeting
        self.notes = notes
        self.entries = entries
    }
}
