import Bindings

extension SearchKind {
    init(_ value: Bindings.SearchKind) {
        switch value {
        case .meeting: self = .meeting
        case .chat: self = .chat
        case .dictation: self = .dictation
        }
    }

    var bindings: Bindings.SearchKind {
        switch self {
        case .meeting: .meeting
        case .chat: .chat
        case .dictation: .dictation
        }
    }
}
