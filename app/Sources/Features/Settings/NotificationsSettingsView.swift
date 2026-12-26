#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Notifications.
    struct NotificationsSettingsView: View {
        let model: NotificationsSettingsViewModel
        let header: PaneHeader
        @Environment(\.scenePhase) private var scenePhase

        var body: some View {
            SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
                SettingsSection(
                    String(localized: "macOS notifications"),
                    footer: String(
                        localized:
                            "Reminders, detected calls and dictations that couldn’t be pasted always show. The rest show while Roci is in the background."
                    )
                ) {
                    SettingsRow(String(localized: "Allow notifications")) {
                        PermissionAction(
                            model.access, onAsk: { Task { await model.requestAccess() } },
                            onOpenSettings: model.openSystemSettings)
                    }
                }
                SettingsSection(String(localized: "Notify me about")) {
                    ForEach(model.kinds, id: \.self) { kind in
                        let title = NotificationsSettingsViewModel.title(kind)
                        SettingsRow(title) {
                            Toggle(title, isOn: .saving(model.isOn(kind)) { await model.setKind(kind, on: $0) })
                                .settingsSwitch()
                        }
                        .disabled(model.isBlocked)
                        if kind == .meetingReminders { leadRow }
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
                    String(localized: "Meeting reminder lead time"),
                    selection: .saving(model.leadMinutes, model.setLeadMinutes)
                ) {
                    ForEach(model.settings.meetingLeadMinutesOptions, id: \.self) { minutes in
                        Text("\(minutes) min before").tag(minutes)
                    }
                }
                .settingsMenu()
            }
            .disabled(!model.isOn(.meetingReminders) || model.isBlocked)
        }
    }

    #Preview("Notifications", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        let model = NotificationsSettingsViewModel(client: MockClient.demo(), system: PreviewSystemServices())
        NotificationsSettingsView(
            model: model, header: SettingsPane.notifications.header(appName: "App"))
    }
#endif
