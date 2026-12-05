import Client
import Foundation
import Synchronization
import UserNotifications

/// Receives the user's answers to notifications. Installed at launch, so an answer that launches the app isn't lost:
/// answers wait until `deliver(to:)` names where they go (the backend, once it is up).
final class NotificationDelegate: NSObject, UNUserNotificationCenterDelegate, Sendable {
    private let route = Mutex<(target: (@Sendable (NotificationResponse) -> Void)?, waiting: [NotificationResponse])>(
        (nil, []))

    /// Sends every answer, the waiting ones first, to `target`.
    func deliver(to target: @escaping @Sendable (NotificationResponse) -> Void) {
        let waiting = route.withLock { route in
            route.target = target
            defer { route.waiting = [] }
            return route.waiting
        }
        waiting.forEach(target)
    }

    /// The notice's mark for "not while the app is in front" (`Notice.quietInFront`).
    nonisolated static let quietKey = "quietInFront"

    /// Reminders and calls show while the app is in front too; news of its own work (a reply, a recording ready) doesn't:
    /// it is on screen already.
    func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        notification.request.content.userInfo[Self.quietKey] as? Bool == true ? [] : [.banner, .list, .sound]
    }

    func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        let content = response.notification.request.content
        let answer = NotificationResponse(
            id: response.notification.request.identifier,
            action: Self.actionName(response.actionIdentifier),
            userInfo: content.userInfo.reduce(into: [String: String]()) { info, entry in
                if let key = entry.key as? String, let value = entry.value as? String { info[key] = value }
            })
        let target = route.withLock { route in
            if route.target == nil { route.waiting.append(answer) }
            return route.target
        }
        target?(answer)
    }

    private static func actionName(_ identifier: String) -> String {
        switch identifier {
        case UNNotificationDefaultActionIdentifier: "open"
        case UNNotificationDismissActionIdentifier: "dismiss"
        default: identifier
        }
    }
}
