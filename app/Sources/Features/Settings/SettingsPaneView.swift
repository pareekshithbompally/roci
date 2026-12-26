#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// The selected Settings pane, in the main window's detail.
    public struct SettingsPaneView: View {
        @Bindable private var model: SettingsViewModel

        public init(model: SettingsViewModel) {
            self.model = model
        }

        /// A pane drills into its pages on the detail's navigation stack (`ShellView`).
        @ViewBuilder public var body: some View {
            let header = model.pane.header(appName: model.appName)
            switch model.pane {
            case .you: SelfCardView(model: model.you)
            case .general: GeneralSettingsView(model: model.general, onDevice: model.onDevice, header: header)
            case .recording:
                RecordingSettingsView(
                    model: model.general, appName: model.appName, system: model.system, header: header)
            case .providers:
                ProvidersSettingsView(model: model.providers, onDevice: model.onDevice, header: header) {
                    model.path.append($0)
                }
            case .defaultModels:
                DefaultModelsSettingsView(
                    model: model.defaultModels, voices: model.voices, onDevice: model.onDevice, header: header,
                    openProvider: model.openProvider)
            case .storage: StorageSettingsView(model: model.storage, header: header)
            case .mcp: McpSettingsView(model: model.mcp, header: header)
            case .personalization:
                PersonalizationSettingsView(
                    model: model.personalization, defaultModels: model.defaultModels, onDevice: model.onDevice,
                    header: header)
            case .notifications: NotificationsSettingsView(model: model.notifications, header: header)
            case .usage: AnalyticsSettingsView(model: model.analytics, header: header)
            case .integrations:
                IntegrationsSettingsView(model: model.integrations, system: model.system, header: header)
            case .phone: PhoneSettingsView(model: model.phone, appName: model.appName, header: header)
            case .shortcuts: ShortcutsSettingsView(appName: model.appName, header: header)
            case .about:
                AboutSettingsView(system: model.system, pane: .about, runSetupAgain: model.general.runSetupAgain)
            }
        }
    }
#endif
