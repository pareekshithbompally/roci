public enum DictationStart: Sendable, Hashable {
    /// Its id, once it is `starting` and before its model loads.
    case started(id: String)
    /// The microphone permission is missing: not asked yet, or refused.
    case missingPermission(kind: PermissionKind, state: PermissionState)
}
