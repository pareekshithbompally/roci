/// How a dictation ended.
public enum DictationEnding: String, Sendable, Hashable, CaseIterable {
    /// Words came back, for the box.
    case box
    /// Words came back, to send.
    case send
    /// Nothing was said.
    case empty
    /// The model didn't load, the microphone never delivered, or transcription failed (its `DictationFailure` says
    /// which).
    case failed
    /// Cancelled, or stopped before the microphone delivered.
    case cancelled
}
