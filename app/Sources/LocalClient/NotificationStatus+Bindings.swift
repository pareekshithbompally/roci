import Bindings
import Client

extension NotificationStatus {
    init(_ value: Bindings.NotificationStatus) {
        switch value {
        case .authorized: self = .authorized
        case .denied: self = .denied
        case .notDetermined: self = .notDetermined
        case .unsupported: self = .unsupported
        }
    }

    var bindings: Bindings.NotificationStatus {
        switch self {
        case .authorized: .authorized
        case .denied: .denied
        case .notDetermined: .notDetermined
        case .unsupported: .unsupported
        }
    }
}
