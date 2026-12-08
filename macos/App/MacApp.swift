import Client
import Features
import SwiftUI
import UI

/// The app's scenes.
struct MacApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var session: AppSession
    @AppStorage(Appearance.storageKey) private var appearance = Appearance.system
    @Environment(\.scenePhase) private var scenePhase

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
                // The app's links (`<scheme>://…`) run in the open window rather than opening another.
                .onOpenURL { session.open($0) }
                .handlesExternalEvents(preferring: ["*"], allowing: ["*"])
                // Coming forward lets Rust catch up with what changed outside (Hex's meetings).
                .onChange(of: scenePhase) { _, phase in
                    if phase == .active { session.noteAppActive() }
                }
        }
        .commands {
            CommandGroup(replacing: .newItem) {
                menuItem("New Chat", .newChat)
                menuItem("Search…", .search)
                menuItem("Jump to Chat Composer", .focusComposer)
            }
            CommandGroup(replacing: .appSettings) {
                menuItem("Settings…", .openSettings)
            }
        }
        // A Knowledge file's Ask chat, one window per file: Ask again brings it to the front.
        WindowGroup(id: AskView.windowID, for: String.self) { $path in
            Group {
                if let shell = session.shell, let path {
                    AskView(shell: shell, path: path)
                } else {
                    ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
            .preferredColorScheme(appearance.colorScheme)
            .motionStill(ProcessInfo.processInfo.arguments.contains("--still"))
        }
        .defaultSize(width: Layout.askWindowWidth, height: Layout.askWindowHeight)
    }

    /// A menu command with its shortcut from `AppShortcut`.
    private func menuItem(_ title: LocalizedStringKey, _ shortcut: AppShortcut) -> some View {
        Button(title) { session.run(shortcut.command) }
            .keyboardShortcut(shortcut.keyboardShortcut)
    }
}
