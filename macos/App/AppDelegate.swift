import AppKit

/// App-level events SwiftUI doesn't cover: shutting the backend down before the app quits.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    var session: AppSession?

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let session else { return .terminateNow }
        Task {
            await session.shutdown()
            sender.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }
}
