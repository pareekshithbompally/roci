import Bindings
import Client

extension ReasoningEffort {
    init(_ value: Bindings.ReasoningEffort) {
        switch value {
        case .providerDefault: self = .providerDefault
        case .none: self = .none
        case .low: self = .low
        case .medium: self = .medium
        case .high: self = .high
        case .max: self = .max
        }
    }

    var bindings: Bindings.ReasoningEffort {
        switch self {
        case .providerDefault: .providerDefault
        case .none: .none
        case .low: .low
        case .medium: .medium
        case .high: .high
        case .max: .max
        }
    }
}
