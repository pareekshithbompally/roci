import Client
import Observation
import UI

/// Settings › Notifications: whether macOS lets Roci notify, and which kinds it sends. Rust owns the switches, which
/// kinds this Mac offers and the lead times; every change is one typed `NotificationsChange`.
@Observable @MainActor
public final class NotificationsSettingsViewModel {
    public let saving = SaveTracker()
    public private(set) var settings = NotificationSettings()
    public private(set) var access: PermissionAction.State = .unknown

    private let client: any BackendClient
    private let system: any SystemServices

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
    }

    public func load() async {
        await saving.load { settings = try await client.getNotifications() }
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

    /// The kinds this Mac sends, in order.
    public var kinds: [NotificationKind] { settings.kinds }

    public func isOn(_ kind: NotificationKind) -> Bool { settings.prefs.isOn(kind) }

    public func setKind(_ kind: NotificationKind, on: Bool) async {
        settings.prefs.on[kind] = on
        if !(await saving.run { try await client.updateNotifications(.setKind(kind, on: on)) }) {
            if let saved = try? await client.getNotifications() { settings = saved }
        }
    }

    public var leadMinutes: Int { settings.prefs.meetingLeadMinutes }

    public func setLeadMinutes(_ minutes: Int) async {
        settings.prefs.meetingLeadMinutes = minutes
        if !(await saving.run { try await client.updateNotifications(.setMeetingLeadMinutes(minutes)) }) {
            if let saved = try? await client.getNotifications() { settings = saved }
        }
    }

    /// A kind's switch title.
    public static func title(_ kind: NotificationKind) -> String {
        switch kind {
        case .meetingReminders: String(localized: "Meeting reminders")
        case .detectedCalls: String(localized: "Detected calls")
        case .recordingReady: String(localized: "Recording ready")
        case .hexImports: String(localized: "Hex meetings imported")
        case .modelDownloads: String(localized: "Model downloads")
        case .chatReplies: String(localized: "Chat replies")
        case .todoReminders: String(localized: "To-do reminders")
        case .dictations: String(localized: "Dictations that couldn’t be pasted")
        }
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
