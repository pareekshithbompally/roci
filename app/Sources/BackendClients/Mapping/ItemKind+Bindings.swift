import Bindings
import Client

extension ItemKind {
    init(_ value: Bindings.ItemKind) {
        switch value {
        case .meeting: self = .meeting
        case .chat: self = .chat
        case .file: self = .file
        case .dictation: self = .dictation
        }
    }

    var bindings: Bindings.ItemKind {
        switch self {
        case .meeting: .meeting
        case .chat: .chat
        case .file: .file
        case .dictation: .dictation
        }
    }
}
