import Client
import Features
import Sparkle
import SwiftUI
import UI

/// The app's scenes.
struct MacApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var session: AppSession
    /// In-app updates from the releases' appcast (Sparkle); checks on its standard schedule once the user agrees.
    private let updates = SPUStandardUpdaterController(
        startingUpdater: true, updaterDelegate: nil, userDriverDelegate: nil)
    @AppStorage(Appearance.storageKey) private var appearance = Appearance.system
    @AppStorage(MenuBarItem.storageKey) private var showsMenuBarItem = true
    /// The main window's scene id, so the menu bar item can open it again once closed.
    static let mainWindow = "main"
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
        WindowGroup(session.identity.displayName, id: Self.mainWindow) {
            RootView(session: session)
                .preferredColorScheme(appearance.colorScheme)
                // AppKit's own drawing (Markdown pages, formulas) follows the in-app choice too.
                .onChange(of: appearance, initial: true) { _, appearance in NSApp.appearance = appearance.appKit }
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
            CommandGroup(after: .appInfo) {
                CheckForUpdatesView(updater: updates.updater)
            }
            CommandGroup(replacing: .appSettings) {
                menuItem("Settings…", .openSettings)
            }
            // Format: the Markdown commands for notes (Apple Notes' names and keys).
            MarkdownFormatCommands()
        }
        MenuBarExtra(isInserted: $showsMenuBarItem) {
            MenuBarMenu(session: session, updater: updates.updater)
        } label: {
            // The system's record mark while recording; the app's waveform otherwise.
            Image(systemName: session.shell?.isRecording == true ? "record.circle.fill" : "waveform")
        }
    }

    /// A menu command with its shortcut from `AppShortcut`.
    private func menuItem(_ title: LocalizedStringKey, _ shortcut: AppShortcut) -> some View {
        Button(title) { session.run(shortcut.command) }
            .keyboardShortcut(shortcut.keyboardShortcut)
    }
}
