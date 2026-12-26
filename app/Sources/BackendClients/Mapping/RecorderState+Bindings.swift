import Bindings
import Client

extension RecorderState {
    init(_ value: Bindings.RecorderState) {
        switch value {
        case .idle:
            self = .idle
        case .recording(let meetingId, let recordedMs, let paused, let liveStreaming):
            self = .recording(
                meetingId: meetingId, recorded: .milliseconds(recordedMs), paused: paused, liveStreaming: liveStreaming)
        }
    }
}
