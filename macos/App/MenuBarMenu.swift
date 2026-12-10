import Features
import Sparkle
import SwiftUI

/// The menu bar item's menu: recording first (the app's main job), then the window, Settings and Quit.
struct MenuBarMenu: View {
    let session: AppSession
    let updater: SPUUpdater
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        if let shell = session.shell {
            if shell.isRecording {
                Button(
                    shell.recorder.isPaused
                        ? String(localized: "Resume Recording") : String(localized: "Pause Recording")
                ) { Task { await shell.togglePause() } }
            }
            Button(shell.isRecording ? String(localized: "Stop Recording") : String(localized: "Record")) {
                session.run(.toggleRecording)
            }
            .keyboardShortcut(AppShortcut.toggleRecording.keyboardShortcut)
            Divider()
        }
        Button(String(localized: "Open \(session.identity.displayName)")) { open() }
        Button(String(localized: "Settings…")) {
            open()
            session.run(.openSettings)
        }
        CheckForUpdatesView(updater: updater)
        Divider()
        Button(String(localized: "Quit \(session.identity.displayName)")) { NSApp.terminate(nil) }
            .keyboardShortcut("q")
    }

    /// Brings the window forward, opening it again when it was closed.
    private func open() {
        if AppSession.mainWindow != nil {
            session.showWindow()
        } else {
            openWindow(id: MacApp.mainWindow)
            NSApp.activate()
        }
    }
}
