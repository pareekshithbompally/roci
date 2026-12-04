import Client
import Observation
import UI

/// Settings › Notifications: whether macOS lets Roci notify, and which kinds it sends.
@Observable @MainActor
public final class NotificationsSettingsViewModel {
    /// A kind's switch, shown when this Mac offers it.
    public struct Kind: Identifiable, Sendable {
        public let id: WritableKeyPath<NotificationPrefs, Bool> & Sendable
        public let title: String
    }

    public let saving = SaveTracker()
    public let prefs: StoredValue<NotificationPrefs>
    public private(set) var access: PermissionAction.State = .unknown
    /// The minutes before a meeting a reminder may show.
    public static let leadMinutes = [1, 2, 5, 10]

    private let client: any BackendClient
    private let system: any SystemServices

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
        prefs = StoredValue(client: client, saving: saving)
    }

    public func load() async {
        await prefs.load()
        await refreshAccess()
    }

    /// Reads the permission again (it may have changed in System Settings while Roci was in the background).
    public func refreshAccess() async {
        access = Self.state(await client.getNotificationStatus())
    }

    public func requestAccess() async {
        await saving.run { access = Self.state(try await client.requestNotificationPermission()) }
    }

    public func openSystemSettings() {
        system.openSettings(.notifications)
    }

    /// macOS won't deliver them: the switches can't help until it does.
    public var isBlocked: Bool { access == .deniedInSettings }

    /// The kinds this Mac sends, in the old app's order. Meeting reminders lead; their lead time is its own row.
    public var kinds: [Kind] {
        let capabilities = client.capabilities()
        let all: [(Kind, offered: Bool)] = [
            (Kind(id: \.meetingReminders, title: String(localized: "Meeting reminders")), capabilities.calendar),
            (Kind(id: \.detectedCalls, title: String(localized: "Detected calls")), capabilities.callDetection),
            (Kind(id: \.recordingReady, title: String(localized: "Recording ready")), true),
            (Kind(id: \.hexImports, title: String(localized: "Hex meetings imported")), true),
            (Kind(id: \.modelDownloads, title: String(localized: "Model downloads")), capabilities.llamaServer),
            (Kind(id: \.chatReplies, title: String(localized: "Chat replies")), true),
            (Kind(id: \.todoReminders, title: String(localized: "To-do reminders")), true),
        ]
        return all.filter(\.offered).map(\.0)
    }

    private static func state(_ status: NotificationStatus) -> PermissionAction.State {
        switch status {
        case .authorized: .allowed
        case .notDetermined: .askable
        case .denied: .deniedInSettings
        case .unsupported: .unknown
        }
    }
}
