import AppKit
import BackendClients
import Client
import Features
import Foundation
import Observation

/// The running app's backend: started once at launch, shut down before quitting.
@Observable @MainActor
final class AppSession {
    enum State {
        case starting
        case ready(ShellViewModel)
        case failed(ClientError)
    }

    private(set) var state: State = .starting {
        didSet { answerWaiting() }
    }
    let identity: AppIdentity
    /// In-app updates from the releases' appcast (Sparkle): the app menu, the menu bar and Settings › About use it.
    let updates = SoftwareUpdate()
    let notificationDelegate = NotificationDelegate()
    private let eventKit = EventKitStore()
    private var calendarObservers: [any NSObjectProtocol] = []
    private(set) var integrations: Integrations?
    private var network: NetworkMonitor?
    private var phoneWakeHold: PhoneWakeHold?
    /// The system's memory-pressure warnings, while the backend runs.
    private var memoryPressure: (any DispatchSourceMemoryPressure)?
    private var dictationPanel: DictationPanel?
    private var menuObservers: [any NSObjectProtocol] = []
    private var windowObserver: (any NSObjectProtocol)?
    private var sleepObserver: (any NSObjectProtocol)?

    init(identity: AppIdentity) {
        self.identity = identity
    }

    /// The Apple frameworks the backend uses (ADR 0020).
    private var platform: PlatformServices {
        PlatformServices(
            onDeviceModel: FoundationOnDeviceModel(),
            speechRecognizer: AnalyzerSpeechRecognizer(appName: identity.displayName),
            duplexAudio: VoiceProcessingAudio(),
            pdfReader: PDFKitTextReader(),
            calendar: EventKitCalendar(eventKit: eventKit),
            notes: NotesAutomation(identity: identity),
            notices: UserNotificationCenter(),
            pairing: ComputerNetwork())
    }

    var shell: ShellViewModel? {
        if case .ready(let shell) = state { shell } else { nil }
    }

    var client: (any BackendClient)? { shell?.client }

    /// Runs a shortcut's command from the menu or a system-wide hot key.
    func run(_ command: AppShortcut.Command) {
        if !command.staysInBackground { showWindow() }
        guard let shell else { return }
        Task { await shell.perform(command) }
    }

    /// Runs one of the app's links (`<scheme>://record` …), parsed by Rust; others are ignored.
    func open(_ url: URL) {
        guard let action = UrlAction.parse(url, scheme: identity.urlScheme) else { return }
        Task { try? await perform(action) }
    }

    /// Runs a link's, a Spotlight result's or a system action's job once the backend is up; throws when it can't start.
    func perform(_ action: UrlAction) async throws {
        let shell = try await readyShell()
        switch action {
        case .stop: break
        // `showWindow` sends the show link itself, so the link only brings forward what it opened.
        case .show: bringForward()
        default: showWindow()
        }
        await shell.run(action)
    }

    /// The shell, once the backend has started; throws what stopped it from starting.
    func readyShell() async throws -> ShellViewModel {
        switch state {
        case .ready(let shell): return shell
        case .failed(let error): throw error
        case .starting: return try await withCheckedThrowingContinuation { waiting.append($0) }
        }
    }

    /// Who waits for the backend to start.
    private var waiting: [CheckedContinuation<ShellViewModel, any Error>] = []

    private func answerWaiting() {
        let result: Result<ShellViewModel, any Error>
        switch state {
        case .starting: return
        case .ready(let shell): result = .success(shell)
        case .failed(let error): result = .failure(error)
        }
        let answered = waiting
        waiting = []
        for continuation in answered { continuation.resume(with: result) }
    }

    /// The app came forward: the backend catches up with what changed outside it while it's due.
    func noteAppActive() {
        guard let shell else { return }
        Task {
            await shell.client.noteAppActive()
            await shell.noteAppActive()
        }
    }

    /// Brings the app in front with its main window, opening the window again when it was closed.
    func showWindow() {
        guard Self.mainWindow == nil else { return bringForward() }
        guard !isOpeningWindow else { return }
        let show = UrlActionLink.list(scheme: identity.urlScheme).first { $0.kind == .show }
        guard let link = show.flatMap({ URL(string: $0.link) }) else { return }
        isOpeningWindow = true
        Task {
            defer { isOpeningWindow = false }
            // To this copy of the app: another one may be registered for the link.
            _ = try? await NSWorkspace.shared.open(
                [link], withApplicationAt: Bundle.main.bundleURL, configuration: NSWorkspace.OpenConfiguration())
        }
    }

    /// The closed window is on its way: asking twice would open two.
    private var isOpeningWindow = false

    private func bringForward() {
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
            let hold = PhoneWakeHold(client: client)
            hold.start()
            phoneWakeHold = hold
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
            watchSleep(shell)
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
        /// The real backend on `folder`, sealing keys under a test Keychain item, with no Apple services.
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

        /// `--data <folder>` and `--backend-temp <folder>`.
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

    /// The Mac going to sleep ends a voice conversation: nobody is there to talk to.
    private func watchSleep(_ shell: ShellViewModel) {
        sleepObserver = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.willSleepNotification, object: nil, queue: .main
        ) { [weak shell] _ in
            MainActor.assumeIsolated { shell?.voice.conversation.end() }
        }
    }

    /// False when the process must end without its teardown.
    func shutdown() async -> Bool {
        memoryPressure?.cancel()
        memoryPressure = nil
        phoneWakeHold?.stop()
        await shell?.finishWrites()
        return await client?.shutdown() ?? true
    }
}
