import Foundation

/// Another meeting that discussed the same people, organizations or projects.
public struct SharedMeeting: Sendable, Hashable, Identifiable {
    public var meeting: MeetingRef
    /// What both discussed, the rarest first.
    public var names: [String]
    public var id: String { meeting.id }

    public init(
        meeting: MeetingRef,
        names: [String]
    ) {
        self.meeting = meeting
        self.names = names
    }
}
