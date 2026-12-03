/// What the UI offers beside an error.
public enum Recovery: Sendable, Hashable {
    case none
    case retry
    case openSettings(SettingsPane)
    case downloadAgain
    /// Ask the user to allow Keychain access, then retry.
    case allowKeychain
}
