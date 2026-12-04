import Client
import SwiftUI
import UI

/// The selected Settings pane, in the main window's detail.
public struct SettingsPaneView: View {
    @Bindable private var model: SettingsViewModel

    public init(model: SettingsViewModel) {
        self.model = model
    }

    /// Every pane drills into its pages on one stack, which starts over when the pane changes.
    public var body: some View {
        NavigationStack { pane }.id(model.pane)
    }

    @ViewBuilder private var pane: some View {
        let header = model.pane.header(appName: model.appName)
        switch model.pane {
        case .general: GeneralSettingsView(model: model.general, header: header)
        case .providers: ProvidersSettingsView(model: model.providers, header: header)
        case .defaultModels: DefaultModelsSettingsView(model: model.defaultModels, header: header)
        case .notifications: NotificationsSettingsView(model: model.notifications, header: header)
        case .shortcuts: ShortcutsSettingsView(header: header)
        case .about: AboutSettingsView(system: model.system, pane: .about)
        default:
            SettingsPage(header: header) {
                Text("This pane comes next.").font(Typography.body).foregroundStyle(Palette.secondaryText)
            }
        }
    }
}
