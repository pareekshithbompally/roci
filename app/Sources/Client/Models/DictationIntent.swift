/// What Stop does with a dictation's words: puts them in the box, or sends them.
public enum DictationIntent: String, Sendable, Hashable, CaseIterable {
    case box
    case send
}
