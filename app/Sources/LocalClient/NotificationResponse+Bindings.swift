import Bindings
import Client
import Foundation

extension NotificationResponse {
    init(_ value: Bindings.NotificationResponse) {
        self.init(
            id: value.id,
            action: value.action,
            userInfo: value.userInfo
        )
    }

    var bindings: Bindings.NotificationResponse {
        Bindings.NotificationResponse(
            id: id,
            action: action,
            userInfo: userInfo
        )
    }
}
