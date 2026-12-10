import Client
import UI

extension PermissionAction.State {
    /// Where notification permission stands, as a permission row shows it.
    init(_ status: NotificationStatus) {
        switch status {
        case .authorized: self = .allowed
        case .notDetermined: self = .askable
        case .denied: self = .deniedInSettings
        case .unsupported: self = .unknown
        }
    }
}
