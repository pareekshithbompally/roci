import Bindings
import Client

extension DictationIntent {
    var bindings: Bindings.DictationIntent {
        switch self {
        case .box: .box
        case .send: .send
        }
    }
}
