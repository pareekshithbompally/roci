/// What a recording's page shows besides its words: the sources that dropped, and the in-app question's minutes.
public struct RecordingNotices: Sendable, Hashable {
    public var dropped: [MeetingSource]
    /// The recording check is asking on the page (notifications off): minutes with nothing heard; nil when not.
    public var asking: Int?

    public init(dropped: [MeetingSource] = [], asking: Int? = nil) {
        self.dropped = dropped
        self.asking = asking
    }
}
