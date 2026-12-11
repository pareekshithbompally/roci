import Bindings

extension RecordingNotices {
    init(_ value: Bindings.RecordingNotices) {
        self.init(dropped: value.dropped.map(MeetingSource.init), asking: value.asking.map(Int.init))
    }
}
