/// What the UI offers beside an error.
public enum Recovery: Sendable, Hashable {
    case none
    case retry
    case openSettings(SettingsPane)
    case downloadAgain
    /// Ask the user to allow Keychain access, then retry.
    case allowKeychain
}

/// What the backend says the user can do about a failure (Rust's `Recovery`); `ClientError.recovery` turns it into the
/// place the UI opens.
public enum RecoveryMeaning: Sendable, Hashable {
    case addApiKey(provider: String)
    case chooseModel(job: ModelChoiceJob)
    case chooseLanguages
    case enableIntegration(kind: IntegrationKind)
    case retry
    case downloadAgain
    case allowKeychain
}
