import Client
import Foundation
import UserNotifications

/// Local notifications through UserNotifications: permission, button sets, notices now or at a time, withdrawal.
final class UserNotificationCenter: NoticeCenter {
    private var center: UNUserNotificationCenter { .current() }

    func status() async throws -> NotificationStatus {
        switch await center.notificationSettings().authorizationStatus {
        case .authorized, .provisional: .authorized
        case .denied: .denied
        default: .notDetermined
        }
    }

    /// Raises the system prompt when undecided.
    func requestPermission() async throws -> (status: NotificationStatus, error: String?) {
        var failure: String?
        do {
            _ = try await center.requestAuthorization(options: [.alert, .sound])
        } catch {
            failure = String(describing: error)
        }
        return (try await status(), failure)
    }

    func setCategories(_ categories: [NoticeCategory]) async throws {
        center.setNotificationCategories(
            Set(
                categories.map { category in
                    UNNotificationCategory(
                        identifier: category.id,
                        actions: category.actions.map { UNNotificationAction(identifier: $0.id, title: $0.title) },
                        intentIdentifiers: [])
                }))
    }

    /// Shows `notice` now, or hands it to the system for `at`; reusing an id replaces the earlier one.
    func show(_ notice: Notice, at: Date?) async throws {
        let content = UNMutableNotificationContent()
        content.title = notice.title
        content.body = notice.body
        content.sound = .default
        content.categoryIdentifier = notice.category ?? ""
        var info: [String: Any] = notice.userInfo
        if notice.quietInFront { info[NotificationDelegate.quietKey] = true }
        content.userInfo = info
        do {
            try await center.add(
                UNNotificationRequest(identifier: notice.id, content: content, trigger: Self.trigger(at)))
        } catch {
            throw PlatformFailure.failed(error.localizedDescription)
        }
    }

    func remove(ids: [String]) async throws {
        center.removeDeliveredNotifications(withIdentifiers: ids)
        center.removePendingNotificationRequests(withIdentifiers: ids)
    }

    /// Withdraws every notice still waiting whose id starts with `prefix`, queued by an earlier run.
    func removePending(prefix: String) async throws {
        let pending = await center.pendingNotificationRequests()
        center.removePendingNotificationRequests(
            withIdentifiers: pending.map(\.identifier).filter { $0.hasPrefix(prefix) })
    }

    /// The system delivers at that absolute moment (the components carry the time zone), through sleep and clock
    /// changes; none, past, or under a second away shows now.
    private static func trigger(_ at: Date?) -> UNNotificationTrigger? {
        guard let at, at.timeIntervalSinceNow >= 1 else { return nil }
        let parts = Calendar.current.dateComponents(
            [.timeZone, .year, .month, .day, .hour, .minute, .second], from: at)
        return UNCalendarNotificationTrigger(dateMatching: parts, repeats: false)
    }
}
