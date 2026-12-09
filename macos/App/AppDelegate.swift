import AppKit
import UserNotifications

/// App-level events SwiftUI doesn't cover: answers to notifications from launch on, and shutting the backend down
/// before the app quits.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    var session: AppSession? {
        didSet { UNUserNotificationCenter.current().delegate = session?.notificationDelegate }
    }

    /// One window, no tabs: a second window on the same page would write over its notes (and ⇧⌘T is notes' Title).
    func applicationWillFinishLaunching(_ notification: Notification) {
        NSWindow.allowsAutomaticWindowTabbing = false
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
