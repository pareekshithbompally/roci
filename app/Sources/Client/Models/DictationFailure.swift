/// Why a dictation ended `failed`: every failed ending carries one, and no other ending does.
public enum DictationFailure: String, Sendable, Hashable, CaseIterable {
    /// The microphone didn't open, or stopped before it delivered.
    case micUnavailable
    /// The speech model didn't load.
    case modelUnavailable
    /// The words couldn't be made from what was heard.
    case transcriptionFailed
}
