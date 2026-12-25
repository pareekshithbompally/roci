import Bindings
import Client
import Foundation

extension Reminder {
    init(_ value: Bindings.ReminderRow) {
        self.init(
            notificationId: Int(value.notificationId),
            fireAt: Date(unixMs: value.fireAt),
            status: value.status,
            createdAt: Date(unixMs: value.createdAt)
        )
    }
}
