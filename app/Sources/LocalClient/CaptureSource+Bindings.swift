import Bindings
import Client

extension CaptureSource {
    init(_ value: Bindings.CaptureSource) {
        switch value {
        case .system: self = .system
        case .microphone: self = .microphone
        case .systemAndMicrophone: self = .systemAndMicrophone
        }
    }

    var bindings: Bindings.CaptureSource {
        switch self {
        case .system: .system
        case .microphone: .microphone
        case .systemAndMicrophone: .systemAndMicrophone
        }
    }
}
