import Bindings
import Client

extension RecordingStart {
    init(_ value: Bindings.RecordingStart) {
        switch value {
        case .started(let meetingId): self = .started(meetingId: meetingId)
        case .missingPermission(let kind, let state):
            self = .missingPermission(kind: PermissionKind(kind), state: PermissionState(state))
        }
    }
}
