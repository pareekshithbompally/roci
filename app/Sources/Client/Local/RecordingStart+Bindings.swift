import Bindings

extension RecordingStart {
    init(_ value: Bindings.RecordingStart) {
        switch value {
        case .started(let meetingId): self = .started(meetingId: meetingId)
        case .missingPermission(let kind): self = .missingPermission(PermissionKind(kind))
        }
    }
}
