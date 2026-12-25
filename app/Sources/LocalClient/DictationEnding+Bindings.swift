import Bindings
import Client

extension DictationEnding {
    init(_ value: Bindings.DictationEnding) {
        switch value {
        case .box: self = .box
        case .send: self = .send
        case .empty: self = .empty
        case .failed: self = .failed
        case .cancelled: self = .cancelled
        }
    }
}
