import Client
import Features
import SwiftUI
import UI

/// The app's scenes.
struct MacApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var session: AppSession
    @AppStorage(Appearance.storageKey) private var appearance = Appearance.system

    init() {
        guard let identity = AppIdentity.fromBundle() else {
            fatalError("This build has no identity values: build it with scripts/build-macos.sh.")
        }
        let session = AppSession(identity: identity)
        _session = State(initialValue: session)
        // Before the first event, so an answer that launched the app reaches the backend.
        delegate.session = session
    }

    var body: some Scene {
        WindowGroup(session.identity.displayName) {
            RootView(session: session)
                .preferredColorScheme(appearance.colorScheme)
                // Tests and snapshots run with motion held, so every screen settles (docs/adr/0025).
                .motionStill(ProcessInfo.processInfo.arguments.contains("--still"))
                .task { await session.start() }
        }
        .commands {
            CommandGroup(replacing: .newItem) {
                Button("New Chat") { session.shell?.newChat() }
                    .keyboardShortcut("n")
                Button("Search…") { session.shell?.showSearch() }
                    .keyboardShortcut("k")
            }
            CommandGroup(replacing: .appSettings) {
                Button("Settings…") { session.shell?.openSettings() }
                    .keyboardShortcut(",")
            }
        }
    }
}
