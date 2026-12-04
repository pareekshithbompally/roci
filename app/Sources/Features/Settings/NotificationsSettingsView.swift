import Client
import SwiftUI
import UI

/// Settings › Notifications.
struct NotificationsSettingsView: View {
    let model: NotificationsSettingsViewModel
    let header: PaneHeader
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure) {
            SettingsSection(
                String(localized: "macOS notifications"),
                footer: String(localized: "Roci notifies you while it is in the background.")
            ) {
                SettingsRow(String(localized: "Allow notifications")) {
                    PermissionAction(
                        model.access, onAsk: { Task { await model.requestAccess() } },
                        onOpenSettings: model.openSystemSettings)
                }
            }
            SettingsSection(String(localized: "Notify me about")) {
                ForEach(model.kinds) { kind in
                    SettingsRow(kind.title) {
                        Toggle(kind.title, isOn: model.prefs.binding(kind.id)).settingsSwitch()
                    }
                    .disabled(model.isBlocked)
                    if kind.id == \NotificationPrefs.meetingReminders { leadRow }
                }
            }
        }
        .task { await model.load() }
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await model.refreshAccess() } }
        }
    }

    private var leadRow: some View {
        SettingsRow(String(localized: "Remind me")) {
            Picker(
                String(localized: "Meeting reminder lead time"), selection: model.prefs.binding(\.meetingLeadMinutes)
            ) {
                ForEach(NotificationsSettingsViewModel.leadMinutes, id: \.self) { minutes in
                    Text("\(minutes) min before").tag(minutes)
                }
            }
            .settingsMenu()
        }
        .disabled(!model.prefs.value.meetingReminders || model.isBlocked)
    }
}

#Preview("Notifications", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    let model = NotificationsSettingsViewModel(client: MockClient.demo(), system: PreviewSystemServices())
    NotificationsSettingsView(
        model: model, header: SettingsPane.notifications.header(appName: "App"))
}
