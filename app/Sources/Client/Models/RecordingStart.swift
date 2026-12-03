public enum RecordingStart: Sendable, Hashable {
    case started(meetingId: String)
    /// macOS refused: the app shows the permission checklist for `kind`.
    case missingPermission(PermissionKind)
}
