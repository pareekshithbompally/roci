import Bindings
import Client

extension DictationFailure {
    init(_ value: Bindings.DictationFailure) {
        switch value {
        case .micUnavailable: self = .micUnavailable
        case .modelUnavailable: self = .modelUnavailable
        case .transcriptionFailed: self = .transcriptionFailed
        }
    }
}
