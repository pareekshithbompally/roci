public enum RecordingStart: Sendable, Hashable {
    case started(meetingId: String)
    /// A permission the recording needs is missing: not asked yet, or refused.
    case missingPermission(kind: PermissionKind, state: PermissionState)
}
