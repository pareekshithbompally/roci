/// The backend's stable error codes (docs/handoff/phase-2.md). The UI keys its text and action on these.
public enum ErrorCode: String, Sendable, Hashable, CaseIterable {
    case setupRequired = "setup_required"
    case unauthorized
    case network
    case provider
    /// The provider sent nothing for too long.
    case providerSilent = "provider_silent"
    /// The provider is limiting this key's requests for now.
    case rateLimited = "rate_limited"
    /// The model answered with no words.
    case emptyReply = "empty_reply"
    case contextTooLong = "context_too_long"
    case invalidOutput = "invalid_output"
    case toolFailed = "tool_failed"
    case mcp
    case unavailable
    case invalidAddress = "invalid_address"
    case needsHttps = "needs_https"
    case notFound = "not_found"
    case conflict
    /// An artifact changed since the page being saved was read: nothing was saved.
    case artifactChanged = "artifact_changed"
    case constraint
    case invalidInput = "invalid_input"
    case checksumMismatch = "checksum_mismatch"
    case keychain
    case database
    /// A newer version of the app wrote the data: only an update can open it.
    case newerData = "newer_data"
    case io
    case `internal`
    case cancelled
    /// A recording has the microphone.
    case micBusyMeeting = "mic_busy_meeting"
    /// A dictation has the microphone.
    case micBusyDictation = "mic_busy_dictation"
    case micBusyConversation = "mic_busy_conversation"
    /// A skill can't be deleted while a routine uses it; the detail names them.
    case inUse = "in_use"
    /// A routine lacks something it needs; the routine says what.
    case missing
    /// A run's meeting had started before it could.
    case tooLate = "too_late"
    /// A run took longer than Settings allows.
    case timeLimit = "time_limit"
    /// Today's runs cost what Settings allows.
    case dailyLimit = "daily_limit"
    /// The model a run uses can't use tools, or can't search the web.
    case noTools = "no_tools"
    case noWebSearch = "no_web_search"
    /// The app quit during a run, twice.
    case interrupted
    /// The paired computer doesn't answer.
    case computerUnreachable = "computer_unreachable"
    /// The paired computer is recording, dictating or in a conversation already.
    case computerBusy = "computer_busy"
    /// A conversation with the paired computer was cut off.
    case voiceEnded = "voice_ended"
    /// The computer removed this device.
    case unpaired
    /// The pairing code was used or ran out.
    case pairingCodeSpent = "pairing_code_spent"
    /// This device's app is older than the computer's.
    case deviceOutdated = "device_outdated"
    /// The computer's app is older than this device's.
    case computerOutdated = "computer_outdated"
    case pairingFailed = "pairing_failed"
    /// The scanned code or opened link isn't a pairing invite.
    case badInvite = "bad_invite"
    case badDeviceKey = "bad_device_key"
    /// The computer's answer isn't one this app can read.
    case unreadableAnswer = "unreadable_answer"
    /// A code this app doesn't know yet: treated as `internal`.
    case unknown
}
