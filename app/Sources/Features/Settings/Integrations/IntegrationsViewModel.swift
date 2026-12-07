import Client
import Foundation
import Observation
import UI

/// Settings › Integrations: the system's apps (Calendar, Reminders, Notes, Spotlight), Hex, coding agents and the
/// app's links. Rust owns each switch and what it drives (the Hex import, the Reminders and Notes rules, the links);
/// this sends one change at a time, asks macOS for access, and opens apps.
@Observable @MainActor
public final class IntegrationsViewModel {
    /// The integrations on this pane, in the order it lists them.
    public static let systemKinds: [IntegrationKind] = [.calendar, .reminders, .appleNotes, .spotlight]

    public private(set) var settings: [IntegrationKind: IntegrationSetting] = [:]
    public private(set) var access: [SystemPermission: PermissionAction.State] = [:]
    public private(set) var reminderLists: [ReminderList] = []
    public private(set) var hexRunning = false
    public private(set) var hexSync = HexSyncState()
    public private(set) var agents: [CodingAgent] = []
    public private(set) var host: McpHostStatus?
    public private(set) var changingAgents = false
    /// The app's links, built by Rust with the app's scheme.
    public let links: [UrlActionLink]
    public let saving = SaveTracker()

    private let client: any BackendClient
    private let system: any SystemServices
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
        links = UrlActionLink.list(scheme: system.identity.urlScheme)
    }

    public var appName: String { system.identity.displayName }

    public func load() async {
        await saving.load {
            for kind in Self.systemKinds + [.hex] {
                settings[kind] = try await client.getIntegration(kind)
            }
        }
        await refreshAccess()
        await refreshApps()
        follow()
    }

    /// Reads macOS access again (it may have changed in System Settings) and what depends on it.
    public func refreshAccess() async {
        for permission in [SystemPermission.calendars, .reminders, .notesAutomation] {
            access[permission] = await system.access(permission)
        }
        reminderLists = access[.reminders] == .allowed ? await system.reminderLists() : []
    }

    /// Hex, the MCP server and the coding agents, as they are now.
    private func refreshApps() async {
        hexRunning = (try? await client.getHexStatus())?.running ?? false
        hexSync = await client.getHexSync()
        host = await client.getMcpHostStatus()
        agents = (try? await client.listCodingAgents()) ?? agents
    }

    public func setting(_ kind: IntegrationKind) -> IntegrationSetting {
        settings[kind] ?? IntegrationSetting()
    }

    // MARK: Switches

    /// Turns an integration on or off. One that needs macOS access asks for it first (it stays off when refused);
    /// Reminders, turned on without a list, then gets one named after the app.
    public func setEnabled(_ kind: IntegrationKind, _ on: Bool) async {
        if on, let permission = IntegrationApps.permission(kind), access[permission] != .allowed {
            await requestAccess(permission)
            guard access[permission] == .allowed else { return }
        }
        settings[kind, default: IntegrationSetting()].enabled = on
        await saving.run {
            if kind == .reminders, on, setting(.reminders).listId == nil {
                let listId = try await system.ensureReminderList(titled: appName)
                try await client.updateIntegration(.reminders, .setListId(listId))
                reminderLists = await system.reminderLists()
            }
            try await client.updateIntegration(kind, .setEnabled(on))
        }
        await reload(kind)
    }

    public func setReminderList(_ listId: String) async {
        settings[.reminders, default: IntegrationSetting()].listId = listId
        await saving.run { try await client.updateIntegration(.reminders, .setListId(listId)) }
        await reload(.reminders)
    }

    /// The saved value again after a change: a failed one shows its failure and the saved value comes back.
    private func reload(_ kind: IntegrationKind) async {
        if let setting = try? await client.getIntegration(kind) { settings[kind] = setting }
    }

    // MARK: Access

    public func requestAccess(_ permission: SystemPermission) async {
        access[permission] = await system.requestAccess(permission)
        if permission == .reminders { await refreshAccess() }
    }

    public func openSettings(_ permission: SystemPermission) {
        system.openSettings(permission.settingsPane)
    }

    // MARK: Hex

    public func openHex() {
        system.openApp(bundleId: IntegrationApps.hex)
    }

    public func syncHex() async {
        await saving.run { hexSync = try await client.syncHex() }
    }

    // MARK: Coding agents

    /// The agents the app can be added to.
    public var availableAgents: [CodingAgent] { agents.filter(\.available) }

    /// On once the app is added to any available agent.
    public var agentsOn: Bool { availableAgents.contains { $0.registration != .none } }

    /// An entry points at a copy of the app that has moved: adding again updates it.
    public var agentsOutdated: Bool { availableAgents.contains { $0.registration == .outdated } }

    /// Adds the app to every available agent, or removes it from them.
    public func setAgents(_ on: Bool) async {
        changingAgents = true
        await saving.run {
            for agent in availableAgents where on ? agent.registration != .current : agent.registration != .none {
                _ =
                    try await
                    (on
                    ? client.registerCodingAgent(agent.id, replaceExisting: agent.registration == .outdated)
                    : client.unregisterCodingAgent(agent.id))
            }
        }
        agents = (try? await client.listCodingAgents()) ?? agents
        changingAgents = false
    }

    // MARK: Events

    private func follow() {
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                guard let self else { return }
                switch event {
                case .hexSyncChanged: hexSync = await client.getHexSync()
                case .settingChanged(let key):
                    if let kind = Self.kind(of: key), let setting = try? await client.getIntegration(kind) {
                        settings[kind] = setting
                    }
                default: break
                }
            }
        }
    }

    private static func kind(of key: SettingKey) -> IntegrationKind? {
        switch key {
        case .calendarIntegration: .calendar
        case .remindersIntegration: .reminders
        case .appleNotesIntegration: .appleNotes
        case .spotlightIntegration: .spotlight
        case .hexIntegration: .hex
        default: nil
        }
    }
}

/// The apps the integrations work with, by bundle id: their icons for the rows, and Hex to open (macOS facts).
enum IntegrationApps {
    static let hex = "anomaly.hex"

    static func bundleId(_ kind: IntegrationKind) -> String? {
        switch kind {
        case .calendar: "com.apple.iCal"
        case .reminders: "com.apple.reminders"
        case .appleNotes: "com.apple.Notes"
        case .spotlight: "com.apple.Spotlight"
        case .hex: hex
        case .appleIntelligence: nil
        }
    }

    /// The access an integration needs from macOS, if any.
    static func permission(_ kind: IntegrationKind) -> SystemPermission? {
        switch kind {
        case .calendar: .calendars
        case .reminders: .reminders
        case .appleNotes: .notesAutomation
        default: nil
        }
    }
}
