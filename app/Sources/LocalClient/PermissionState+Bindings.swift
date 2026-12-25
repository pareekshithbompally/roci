import Bindings
import Client

extension PermissionState {
    init(_ value: Bindings.PermissionState) {
        switch value {
        case .ready: self = .ready
        case .needsRequest: self = .needsRequest
        case .needsSettings: self = .needsSettings
        }
    }

    var bindings: Bindings.PermissionState {
        switch self {
        case .ready: .ready
        case .needsRequest: .needsRequest
        case .needsSettings: .needsSettings
        }
    }
}
