import Bindings
import Client

extension DictationState {
    init(_ value: Bindings.DictationState) {
        switch value {
        case .starting: self = .starting
        case .recording: self = .recording
        case .transcribing: self = .transcribing
        }
    }
}
