/// What a search hit is.
public enum SearchKind: String, Sendable, Hashable, CaseIterable {
    case meeting
    case chat
    case dictation
}
