public enum PermissionState: String, Sendable, Hashable, CaseIterable {
    case ready
    case needsRequest
    case needsSettings
}
