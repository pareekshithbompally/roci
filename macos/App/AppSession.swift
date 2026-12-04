import AppKit
import Client
import Features
import Foundation
import Observation

/// The running app's backend: started once at launch, shut down before quitting. `--mock` runs the app on
/// `MockClient` (UI tests and demos), so it never touches the user's data.
@Observable @MainActor
final class AppSession {
    enum State {
        case starting
        case ready(ShellViewModel)
        case failed(ClientError)
    }

    private(set) var state: State = .starting
    let identity: AppIdentity
    let notificationDelegate = NotificationDelegate()
    private let eventKit = EventKitStore()
    private var calendarObservers: [any NSObjectProtocol] = []
    private(set) var integrations: Integrations?
    private var network: NetworkMonitor?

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
            notices: UserNotificationCenter())
    }

    var shell: ShellViewModel? {
        if case .ready(let shell) = state { shell } else { nil }
    }

    var client: (any BackendClient)? { shell?.client }

    /// Runs a shortcut's command from the menu or a system-wide hot key. All but recording bring Roci's window up.
    func run(_ command: AppShortcut.Command) {
        if command != .toggleRecording { showWindow() }
        guard let shell else { return }
        Task { await shell.perform(command) }
    }

    /// Brings Roci in front with its main window.
    func showWindow() {
        NSApp.activate()
        NSApp.windows.first { $0.canBecomeMain }?.makeKeyAndOrderFront(nil)
    }

    func start() async {
        guard case .starting = state else { return }
        GlobalHotKeys.register { [weak self] command in self?.run(command) }
        if ProcessInfo.processInfo.arguments.contains("--mock") {
            state = .ready(ShellViewModel(client: MockClient.demo(), appName: identity.displayName))
            return
        }
        let bundle = Bundle.main
        let setup = BackendSetup(
            identity: identity,
            resources: bundle.resourceURL?.appending(path: "resources").path ?? "",
            llamaServer: bundle.url(forAuxiliaryExecutable: "llama-server-aarch64-apple-darwin")?.path,
            mcpCommand: bundle.executablePath
        )
        .usingDataFolder(Self.dataFolderArgument())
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
                eventKit: eventKit, reminders: { [weak self] in self?.integrations?.reminders })
            state = .ready(ShellViewModel(client: client, appName: identity.displayName, system: system))
        } catch let error as ClientError {
            state = .failed(error)
        } catch {
            state = .failed(ClientError(code: .internal, detail: String(describing: error)))
        }
    }

    /// `--data <folder>`: run on another data folder (development, or trying a copy of the data while another build
    /// has the real one open).
    private static func dataFolderArgument() -> URL? {
        let arguments = ProcessInfo.processInfo.arguments
        guard let index = arguments.firstIndex(of: "--data"), index + 1 < arguments.count else { return nil }
        return URL(filePath: (arguments[index + 1] as NSString).expandingTildeInPath, directoryHint: .isDirectory)
    }

    func shutdown() async {
        await client?.shutdown()
    }
}
