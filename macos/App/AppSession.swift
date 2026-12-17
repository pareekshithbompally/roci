import AppKit
import Client
import Features
import Foundation
import Observation

/// The running app's backend: started once at launch, shut down before quitting. Debug builds only: `--mock` runs the
/// app on `MockClient` (demos, layout tests); `--backend-temp <folder>` runs the real backend on a test folder with its
/// own Keychain item and no Apple services (UI tests of behaviour); `--data <folder>` opens another data folder.
@Observable @MainActor
final class AppSession {
    enum State {
        case starting
        case ready(ShellViewModel)
        case failed(ClientError)
    }

    private(set) var state: State = .starting {
        didSet { runWaitingActions() }
    }
    let identity: AppIdentity
    /// In-app updates from the releases' appcast (Sparkle): the app menu, the menu bar and Settings › About use it.
    let updates = SoftwareUpdate()
    let notificationDelegate = NotificationDelegate()
    private let eventKit = EventKitStore()
    private var calendarObservers: [any NSObjectProtocol] = []
    private(set) var integrations: Integrations?
    private var network: NetworkMonitor?
    /// The system's memory-pressure warnings, while the backend runs.
    private var memoryPressure: (any DispatchSourceMemoryPressure)?
    private var dictationPanel: DictationPanel?
    private var menuObservers: [any NSObjectProtocol] = []
    private var windowObserver: (any NSObjectProtocol)?

    init(identity: AppIdentity) {
        self.identity = identity
    }

    /// The Apple frameworks the backend uses (ADR 0020).
    private var platform: PlatformServices {
        PlatformServices(
            onDeviceModel: FoundationOnDeviceModel(),
            speechRecognizer: AnalyzerSpeechRecognizer(appName: identity.displayName),
            pdfReader: PDFKitTextReader(),
            calendar: EventKitCalendar(eventKit: eventKit),
            notes: NotesAutomation(identity: identity),
            notices: UserNotificationCenter())
    }

    var shell: ShellViewModel? {
        if case .ready(let shell) = state { shell } else { nil }
    }

    var client: (any BackendClient)? { shell?.client }

    /// Runs a shortcut's command from the menu or a system-wide hot key. All but recording and dictating bring Roci's
    /// window up.
    func run(_ command: AppShortcut.Command) {
        if !command.staysInBackground { showWindow() }
        guard let shell else { return }
        Task { await shell.perform(command) }
    }

    /// Runs one of the app's links (`<scheme>://record` …), parsed by Rust; others are ignored. Every link but Stop
    /// brings the window forward, so a recording a link starts is never out of sight; a link that arrives while the
    /// backend starts waits for it.
    func open(_ url: URL) {
        guard let action = UrlAction.parse(url, scheme: identity.urlScheme) else { return }
        if action != .stop { showWindow() }
        guard let shell else {
            waitingActions.append(action)
            return
        }
        Task { await shell.run(action) }
    }

    private var waitingActions: [UrlAction] = []

    private func runWaitingActions() {
        guard let shell, !waitingActions.isEmpty else { return }
        let actions = waitingActions
        waitingActions = []
        Task { for action in actions { await shell.run(action) } }
    }

    /// The app came forward: the backend catches up with what changed outside it while it's due.
    func noteAppActive() {
        guard let shell else { return }
        Task {
            await shell.client.noteAppActive()
            await shell.noteAppActive()
        }
    }

    /// Brings Roci in front with its main window.
    func showWindow() {
        NSApp.activate()
        Self.mainWindow?.makeKeyAndOrderFront(nil)
    }

    /// The main window, when open (its scene id prefixes SwiftUI's window identifiers; Sparkle's windows don't match).
    static var mainWindow: NSWindow? {
        NSApp.windows.first { $0.identifier?.rawValue.hasPrefix(MacApp.mainWindow) == true }
    }

    func start() async {
        guard case .starting = state else { return }
        GlobalHotKeys.register { [weak self] command in self?.run(command) }
        #if DEBUG
            if ProcessInfo.processInfo.arguments.contains("--mock") {
                become(ShellViewModel(client: MockClient.demo(), appName: identity.displayName))
                return
            }
            if let folder = Self.folderArgument("--backend-temp") {
                await startOnTestFolder(folder)
                return
            }
        #endif
        let bundle = Bundle.main
        let setup = BackendSetup(
            identity: identity,
            resources: bundle.resourceURL?.appending(path: "resources").path ?? "",
            llamaServer: bundle.url(forAuxiliaryExecutable: "llama-server-aarch64-apple-darwin")?.path,
            mcpCommand: bundle.executablePath
        )
        .usingDataFolder(Self.dataFolder)
        do {
            let client = try await LocalClient.start(config: setup, platform: platform)
            notificationDelegate.deliver { client.answerNotification($0) }
            let integrations = Integrations(client: client, identity: identity, eventKit: eventKit)
            calendarObservers = eventKit.observeChanges {
                client.reportCalendarChanged()
                Task { @MainActor in integrations.remindersChanged() }
            }
            integrations.start()
            network = NetworkMonitor { Task { await client.noteNetworkRestored() } }
            self.integrations = integrations
            let system = MacSystemServices(
                dataFolder: URL(filePath: setup.appData, directoryHint: .isDirectory), identity: identity,
                eventKit: eventKit, updates: updates, backend: client,
                reminders: { [weak self] in self?.integrations?.reminders })
            let shell = ShellViewModel(
                client: client, appName: identity.displayName, system: system, inserter: MacTextInserter())
            // Dictating into other apps: the HUD's panel, and the app's window for what it must ask there.
            shell.voice.showWindow = { [weak self] in self?.showWindow() }
            dictationPanel = DictationPanel(voice: shell.voice)
            watchMemoryPressure(shell)
            become(shell)
        } catch let error as ClientError {
            state = .failed(error)
        } catch {
            state = .failed(ClientError(code: .internal, detail: String(describing: error)))
        }
    }

    /// The data folder `--data <folder>` names, in Debug builds; nil (the app's own) in Release.
    private static var dataFolder: URL? {
        #if DEBUG
            folderArgument("--data")
        #else
            nil
        #endif
    }

    #if DEBUG
        /// The real backend on `folder` (made if missing, kept across relaunches), sealing keys under a test Keychain item,
        /// with no Apple services: what UI tests drive. Providers under test point at a local stub server.
        private func startOnTestFolder(_ folder: URL) async {
            try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            var setup = BackendSetup(
                identity: identity, resources: Bundle.main.resourceURL?.appending(path: "resources").path ?? "",
                llamaServer: nil, mcpCommand: nil
            )
            .usingDataFolder(folder)
            setup.keychainService = identity.displayName + " Test Storage"
            setup.keychainAccount = identity.displayName + " Tests"
            do {
                let client = try await LocalClient.start(config: setup, platform: PlatformServices())
                become(ShellViewModel(client: client, appName: identity.displayName))
            } catch let error as ClientError {
                state = .failed(error)
            } catch {
                state = .failed(ClientError(code: .internal, detail: String(describing: error)))
            }
        }

        /// `--data <folder>` (another data folder: development, or a copy of the data while another build has the real one
        /// open) and `--backend-temp <folder>`.
        private static func folderArgument(_ name: String) -> URL? {
            let arguments = ProcessInfo.processInfo.arguments
            guard let index = arguments.firstIndex(of: name), index + 1 < arguments.count else { return nil }
            return URL(filePath: (arguments[index + 1] as NSString).expandingTildeInPath, directoryHint: .isDirectory)
        }
    #endif

    /// The backend is up: the shell follows its events from now on, window or not, and the menu bar and window are watched.
    private func become(_ shell: ShellViewModel) {
        state = .ready(shell)
        Task { await shell.start() }
        Task { await shell.menuBar.reload() }
        watchMenuBar(shell)
        watchWindowClose(shell)
    }

    /// The menu bar item's menu opening and closing (any top-level menu but the app's own): it reads Rust only then.
    private func watchMenuBar(_ shell: ShellViewModel) {
        let center = NotificationCenter.default
        menuObservers = [
            center.addObserver(forName: NSMenu.didBeginTrackingNotification, object: nil, queue: .main) {
                [weak shell] note in
                guard Self.isStatusMenu(note) else { return }
                MainActor.assumeIsolated { shell?.menuBar.opened() }
            },
            center.addObserver(forName: NSMenu.didEndTrackingNotification, object: nil, queue: .main) {
                [weak shell] note in
                guard Self.isStatusMenu(note) else { return }
                MainActor.assumeIsolated { shell?.menuBar.closed() }
            },
        ]
    }

    /// A top-level menu that isn't the app's own menu bar (the menu bar item's).
    private nonisolated static func isStatusMenu(_ note: Notification) -> Bool {
        // Delivered on the main queue (`queue: .main`), where the menu lives.
        nonisolated(unsafe) let menu = note.object as? NSMenu
        return MainActor.assumeIsolated { menu.map { $0 !== NSApp.mainMenu && $0.supermenu == nil } ?? false }
    }

    /// The main window closing: the pages it showed are let go; the backend, voice, hot keys and menu bar keep running.
    private func watchWindowClose(_ shell: ShellViewModel) {
        windowObserver = NotificationCenter.default.addObserver(
            forName: NSWindow.willCloseNotification, object: nil, queue: .main
        ) { [weak shell] note in
            // Delivered on the main queue (`queue: .main`), where the window lives.
            nonisolated(unsafe) let window = note.object as? NSWindow
            MainActor.assumeIsolated {
                guard window?.identifier?.rawValue.hasPrefix(MacApp.mainWindow) == true else { return }
                shell?.releaseMemory()
            }
        }
    }

    /// On a memory-pressure warning (or a critical one) the shell releases what it can spare.
    private func watchMemoryPressure(_ shell: ShellViewModel) {
        let source = DispatchSource.makeMemoryPressureSource(eventMask: [.warning, .critical], queue: .main)
        source.setEventHandler { [weak shell] in
            MainActor.assumeIsolated { shell?.releaseMemory() }
        }
        source.resume()
        memoryPressure = source
    }

    func shutdown() async {
        memoryPressure?.cancel()
        memoryPressure = nil
        await shell?.finishWrites()
        await client?.shutdown()
    }
}
