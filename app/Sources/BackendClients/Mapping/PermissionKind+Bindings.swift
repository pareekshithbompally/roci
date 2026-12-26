import Bindings
import Client

extension PermissionKind {
    init(_ value: Bindings.PermissionKind) {
        switch value {
        case .microphone: self = .microphone
        case .systemAudio: self = .systemAudio
        }
    }

    var bindings: Bindings.PermissionKind {
        switch self {
        case .microphone: .microphone
        case .systemAudio: .systemAudio
        }
    }
}
