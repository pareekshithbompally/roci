import AppKit
import UserNotifications

/// App-level events SwiftUI doesn't cover: answers to notifications from launch on, and shutting the backend down
/// before the app quits.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    var session: AppSession? {
        didSet { UNUserNotificationCenter.current().delegate = session?.notificationDelegate }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let session else { return .terminateNow }
        Task {
            await session.shutdown()
            sender.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }
}
