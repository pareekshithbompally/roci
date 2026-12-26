import Bindings
import Client

extension Registration {
    init(_ value: Bindings.Registration) {
        switch value {
        case .none: self = .none
        case .current: self = .current
        case .outdated: self = .outdated
        }
    }

    var bindings: Bindings.Registration {
        switch self {
        case .none: .none
        case .current: .current
        case .outdated: .outdated
        }
    }
}
