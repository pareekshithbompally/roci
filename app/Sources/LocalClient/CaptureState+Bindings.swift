import Bindings
import Client

extension CaptureState {
    init(_ value: Bindings.CaptureState) {
        switch value {
        case .dropped: self = .dropped
        case .restored: self = .restored
        }
    }
}
