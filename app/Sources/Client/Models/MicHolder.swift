/// What holds the microphone when a recording, a dictation or a voice conversation is refused (`ClientError.micHolder`).
public enum MicHolder: String, Sendable, Hashable, CaseIterable {
    case meeting
    case dictation
    case conversation
}
