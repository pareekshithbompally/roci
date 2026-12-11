import Client
import Observation
import UI

/// The first-run setup (once; Settings › General runs it again): welcome, permissions, then where models come from.
@Observable @MainActor
public final class OnboardingViewModel: Identifiable {
    public enum Step: Int, CaseIterable, Sendable {
        case welcome, permissions, models
    }

    public private(set) var step = Step.welcome
    public private(set) var microphone: PermissionAction.State = .unknown
    public private(set) var systemAudio: PermissionAction.State = .unknown
    public private(set) var calendar: PermissionAction.State = .unknown
    public private(set) var notifications: PermissionAction.State = .unknown

    private let client: any BackendClient
    private let system: any SystemServices
    private let onFinish: (SettingsPane?) -> Void

    /// `onFinish` closes the setup, opening Settings at a pane when the user chose to set models up now.
    public init(client: any BackendClient, system: any SystemServices, onFinish: @escaping (SettingsPane?) -> Void) {
        self.client = client
        self.system = system
        self.onFinish = onFinish
    }

    public var isFirst: Bool { step == .welcome }

    public func next() async {
        guard let following = Step(rawValue: step.rawValue + 1) else { return }
        step = following
        if step == .permissions { await readPermissions() }
    }

    public func back() {
        step = Step(rawValue: step.rawValue - 1) ?? .welcome
    }

    /// Reads where each permission stands (they may change in System Settings while the setup is open).
    public func readPermissions() async {
        microphone = await system.access(.microphone)
        systemAudio = await system.access(.systemAudio)
        calendar = await system.access(.calendars)
        notifications = PermissionAction.State(await client.getNotificationStatus())
    }

    public func ask(_ permission: SystemPermission) async {
        _ = await system.requestAccess(permission)
        await readPermissions()
    }

    public func askNotifications() async {
        _ = try? await client.requestNotificationPermission()
        await readPermissions()
    }

    public func openSettings(_ pane: SystemSettingsPane) {
        system.openSettings(pane)
    }

    /// Ends the setup for good (finished or skipped), then opens `pane` when given.
    public func finish(opening pane: SettingsPane? = nil) async {
        try? await client.updateGeneral(.setOnboarded(true))
        onFinish(pane)
    }
}
