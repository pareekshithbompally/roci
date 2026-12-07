/// Where a dictation is.
public enum DictationState: String, Sendable, Hashable, CaseIterable {
    /// The microphone is opening.
    case starting
    /// The microphone is delivering audio.
    case recording
    /// The microphone is closed and the words are being finished.
    case transcribing
}
