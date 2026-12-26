import Bindings
import Client

extension IndexScope {
    init(_ value: Bindings.Scope) {
        switch value {
        case .all: self = .all
        case .meetings: self = .meetings
        case .chats: self = .chats
        }
    }

    var bindings: Bindings.Scope {
        switch self {
        case .all: .all
        case .meetings: .meetings
        case .chats: .chats
        }
    }
}
