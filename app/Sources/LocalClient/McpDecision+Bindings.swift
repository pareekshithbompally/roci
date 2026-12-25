import Bindings
import Client

extension McpDecision {
    init(_ value: Bindings.McpDecision) {
        switch value {
        case .allow: self = .allow
        case .allowAlways: self = .allowAlways
        case .deny: self = .deny
        }
    }

    var bindings: Bindings.McpDecision {
        switch self {
        case .allow: .allow
        case .allowAlways: .allowAlways
        case .deny: .deny
        }
    }
}
