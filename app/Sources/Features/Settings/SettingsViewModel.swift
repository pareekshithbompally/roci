import Client
import Foundation
import Observation
import SwiftUI
import UI

/// Settings, shown in the main window: which pane shows, and each pane's model (kept while Settings is open).
@Observable @MainActor
public final class SettingsViewModel {
    public struct Group: Sendable {
        /// nil: the panes stand on their own (About, last).
        public let title: String?
        public let panes: [SettingsPane]
    }

    public static let groups = [
        Group(
            title: String(localized: "App"),
            panes: [.general, .recording, .notifications, .integrations, .phone, .shortcuts]),
        Group(title: String(localized: "AI"), panes: [.providers, .defaultModels, .personalization, .mcp]),
        Group(title: String(localized: "Data"), panes: [.storage, .usage]),
        Group(title: nil, panes: [.about]),
    ]

    public var pane: SettingsPane {
        didSet { if pane != oldValue { path = NavigationPath() } }
    }
    /// The pages drilled into from the pane, on the detail's navigation stack; a new pane starts over.
    public var path = NavigationPath()
    public let appName: String
    /// macOS beyond the backend, for the panes that need it (ADR 0026).
    public let system: any SystemServices
    /// The user's own card.
    public let you: EntityViewModel
    public let general: GeneralSettingsViewModel
    public let providers: ProvidersViewModel
    public let defaultModels: DefaultModelsViewModel
    public let voices: VoicesViewModel
    public let notifications: NotificationsSettingsViewModel
    public let onDevice: OnDeviceViewModel
    public let storage: StorageViewModel
    public let mcp: McpViewModel
    public let personalization: PersonalizationViewModel
    public let integrations: IntegrationsViewModel
    public let analytics: AnalyticsViewModel
    public let phone: PhoneSettingsViewModel

    public init(
        client: any BackendClient, appName: String, system: any SystemServices = PreviewSystemServices(),
        pane: SettingsPane = .general
    ) {
        self.appName = appName
        self.system = system
        self.pane = pane
        you = EntityViewModel(client: client, id: nil)
        general = GeneralSettingsViewModel(client: client, system: system)
        providers = ProvidersViewModel(client: client)
        defaultModels = DefaultModelsViewModel(client: client, system: system)
        voices = VoicesViewModel(client: client)
        notifications = NotificationsSettingsViewModel(client: client, system: system)
        onDevice = OnDeviceViewModel(client: client, system: system)
        storage = StorageViewModel(client: client, system: system)
        mcp = McpViewModel(client: client)
        personalization = PersonalizationViewModel(client: client)
        integrations = IntegrationsViewModel(client: client, system: system)
        analytics = AnalyticsViewModel(client: client)
        phone = PhoneSettingsViewModel(client: client)
    }

    /// Opens a provider's page in Providers.
    func openProvider(_ provider: String) {
        pane = .providers
        path.append(ProvidersViewModel.Route.provider(provider))
    }

    /// Loads every pane at once when Settings first opens, so switching panes finds their data there.
    public func load() async {
        async let general: Void = general.load()
        async let providers: Void = providers.load()
        async let defaultModels: Void = defaultModels.load()
        async let notifications: Void = notifications.load()
        async let onDevice: Void = onDevice.load()
        async let storage: Void = storage.load()
        async let mcp: Void = mcp.load()
        async let personalization: Void = personalization.load()
        async let integrations: Void = integrations.load()
        async let analytics: Void = analytics.load()
        _ = await (
            general, providers, defaultModels, notifications, onDevice, storage, mcp, personalization, integrations,
            analytics
        )
    }
}

extension SettingsPane {
    public var title: String {
        switch self {
        case .you: PeopleCopy.you
        case .providers: String(localized: "Providers")
        case .defaultModels: String(localized: "Default Models")
        case .personalization: String(localized: "Personalization")
        case .mcp: String(localized: "MCP Servers")
        case .storage: String(localized: "Storage")
        case .usage: String(localized: "Analytics")
        case .general: String(localized: "General")
        case .recording: String(localized: "Recording & Dictation")
        case .notifications: String(localized: "Notifications")
        case .integrations: String(localized: "Integrations")
        case .phone: String(localized: "iPhone")
        case .shortcuts: String(localized: "Shortcuts")
        case .about: String(localized: "About")
        }
    }

    /// What the pane covers, under its name in its header (the old app's words).
    public func description(appName: String) -> String {
        switch self {
        case .you: PeopleCopy.whyYourCard
        case .providers:
            String(
                localized:
                    "The AI services \(appName) can use: your own keys, your own servers, and models on this device.")
        case .defaultModels:
            String(
                localized: "The model \(appName) uses for each job: chat, transcription, summaries, speech and images.")
        case .personalization:
            String(localized: "How \(appName) answers you, what it remembers, and the words it should hear right.")
        case .mcp: String(localized: "Give chat tools from other apps and services.")
        case .storage: String(localized: "What \(appName) keeps on this device, for how long, and the space it takes.")
        case .usage: String(localized: "What your AI requests used and cost, and what each model charges.")
        case .general: String(localized: "How \(appName) looks and searches.")
        case .recording: String(localized: "How \(appName) records, transcribes and dictates.")
        case .notifications: String(localized: "Meeting reminders and alerts, and when \(appName) sends them.")
        case .integrations:
            String(localized: "Connect \(appName) to Calendar, Reminders, Notes, Spotlight and your coding agents.")
        case .phone: String(localized: "Use your chats and dictations on your iPhone, through this Mac.")
        case .shortcuts: String(localized: "The keys \(appName) answers to, in the app and anywhere on your Mac.")
        case .about: String(localized: "Private meeting notes and AI chat for Mac, iPhone and iPad.")
        }
    }

    /// The pane's art (sidebar, header), in the current appearance.
    @MainActor public var art: Image {
        switch self {
        case .you, .phone: Image(systemName: systemImage)
        case .about: Art.appIcon
        case .recording: Art.pane("welcome-talk")
        default: Art.pane(rawValue)
        }
    }

    /// The header that leads the pane.
    @MainActor public func header(appName: String) -> PaneHeader {
        PaneHeader(art: art, title: title, description: description(appName: appName))
    }

    public var systemImage: String {
        switch self {
        case .you: "person.text.rectangle"
        case .providers: "cloud"
        case .defaultModels: "cpu"
        case .personalization: "person.crop.circle"
        case .mcp: "puzzlepiece.extension"
        case .storage: "internaldrive"
        case .usage: "chart.bar"
        case .general: "gearshape"
        case .recording: "waveform"
        case .notifications: "bell"
        case .integrations: "square.grid.2x2"
        case .phone: "iphone"
        case .shortcuts: "command"
        case .about: "info.circle"
        }
    }
}
