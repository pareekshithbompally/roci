import Foundation

public enum RecorderState: Sendable, Hashable {
    case idle
    /// `recorded` excludes paused time. `liveStreaming`: the in-call audio goes out as frames, not chunks.
    case recording(meetingId: String, recorded: Duration, paused: Bool, liveStreaming: Bool)

    public var meetingId: String? {
        if case .recording(let id, _, _, _) = self { id } else { nil }
    }

    public var isPaused: Bool {
        if case .recording(_, _, let paused, _) = self { paused } else { false }
    }
}
