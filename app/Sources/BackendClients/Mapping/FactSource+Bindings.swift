import Bindings
import Client

extension FactSource {
    init(_ value: Bindings.FactSource) {
        switch value {
        case .user: self = .user
        case .provider: self = .provider
        case .catalog: self = .catalog
        case .similarName: self = .similarName
        case .nameRule: self = .nameRule
        case .`default`: self = .`default`
        }
    }

    var bindings: Bindings.FactSource {
        switch self {
        case .user: .user
        case .provider: .provider
        case .catalog: .catalog
        case .similarName: .similarName
        case .nameRule: .nameRule
        case .`default`: .`default`
        }
    }
}
