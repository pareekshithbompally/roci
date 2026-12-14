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

    /// The backend, hot keys, dictation and the menu bar start with the app, not with its window.
    func applicationDidFinishLaunching(_ notification: Notification) {
        guard let session else { return }
        Task { await session.start() }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let session else { return .terminateNow }
        let recording = session.shell?.isRecording == true
        if recording, !Self.confirmStopRecording() { return .terminateCancel }
        Task {
            if recording { await session.shell?.stopRecording(saveForLater: false) }
            await session.shutdown()
            sender.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }

    /// Asks before quitting stops a meeting's recording (app-modal, so it shows with no window open).
    private static func confirmStopRecording() -> Bool {
        let alert = NSAlert()
        alert.messageText = String(localized: "A meeting is being recorded")
        alert.informativeText = String(localized: "Quitting stops the recording and saves it.")
        alert.addButton(withTitle: String(localized: "Stop and Quit"))
        alert.addButton(withTitle: String(localized: "Cancel"))
        return alert.runModal() == .alertFirstButtonReturn
    }
}
