import Client

extension SearchKind {
    /// The hit's symbol, the one its kind has in every list (`SessionSymbol`).
    public var symbol: String {
        switch self {
        case .meeting: SessionSymbol.meeting
        case .chat: SessionSymbol.chat
        case .dictation: SessionSymbol.dictation
        case .file: SessionSymbol.document
        }
    }
}
