import Bindings
import Client

extension SourceState {
    init(_ value: Bindings.SourceState) {
        switch value {
        case .pending: self = .pending
        case .ready: self = .ready
        case .failed: self = .failed
        }
    }

    var bindings: Bindings.SourceState {
        switch self {
        case .pending: .pending
        case .ready: .ready
        case .failed: .failed
        }
    }
}
