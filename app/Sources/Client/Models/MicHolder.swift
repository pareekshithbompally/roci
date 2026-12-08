/// What holds the microphone when a recording or a dictation is refused (`ClientError.micHolder`).
public enum MicHolder: String, Sendable, Hashable, CaseIterable {
    case meeting
    case dictation
}
