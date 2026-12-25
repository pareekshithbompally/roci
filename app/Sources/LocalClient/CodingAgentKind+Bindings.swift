import Bindings
import Client

extension CodingAgentKind {
    init(_ value: Bindings.AgentId) {
        switch value {
        case .claudeCode: self = .claudeCode
        case .codex: self = .codex
        case .opencode: self = .opencode
        }
    }

    var bindings: Bindings.AgentId {
        switch self {
        case .claudeCode: .claudeCode
        case .codex: .codex
        case .opencode: .opencode
        }
    }
}
