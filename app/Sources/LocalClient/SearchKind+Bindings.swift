import Bindings
import Client

extension SearchKind {
    init(_ value: Bindings.SearchKind) {
        switch value {
        case .meeting: self = .meeting
        case .chat: self = .chat
        case .dictation: self = .dictation
        case .file: self = .file
        }
    }

    var bindings: Bindings.SearchKind {
        switch self {
        case .meeting: .meeting
        case .chat: .chat
        case .dictation: .dictation
        case .file: .file
        }
    }
}
