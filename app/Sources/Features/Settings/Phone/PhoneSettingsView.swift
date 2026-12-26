#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › iPhone.
    struct PhoneSettingsView: View {
        let model: PhoneSettingsViewModel
        let appName: String
        let header: PaneHeader
        @State private var removing: PairedDevice?

        var body: some View {
            SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
                if let invite = model.invite { codeSection(invite) }
                if !model.devices.isEmpty {
                    devicesSection
                    routesSection
                } else if model.invite == nil {
                    startSection
                }
            }
            .task {
                await model.load()
                await model.follow()
            }
            .task(id: model.invite) {
                if let invite = model.invite { await model.hideOnceExpired(invite) }
            }
            .onDisappear { Task { await model.hideCode() } }
            .confirmationDialog(
                String(localized: "Remove \(removing?.name ?? "")?"),
                isPresented: Binding(get: { removing != nil }, set: { if !$0 { removing = nil } }),
                titleVisibility: .visible, presenting: removing
            ) { device in
                Button(String(localized: "Remove"), role: .destructive) { Task { await model.remove(device) } }
            } message: { _ in
                Text("It can’t use this Mac until you pair it again.")
            }
        }

        /// Nothing paired: the one thing to do.
        private var startSection: some View {
            SettingsSection {
                SettingsRow(
                    String(localized: "No iPhone Paired"),
                    detail: String(localized: "Scan a code with your iPhone to start.")
                ) {
                    Button(String(localized: "Pair iPhone…")) { Task { await model.showCode() } }.action(.primary)
                }
            }
        }

        private func codeSection(_ invite: PairingInvite) -> some View {
            SettingsSection(String(localized: "Pair an iPhone")) {
                VStack(spacing: Spacing.medium) {
                    QRCode(invite.link, label: String(localized: "Pairing code"))
                    Text("Open \(appName) on your iPhone and scan this code. It works once, for 5 minutes.")
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .multilineTextAlignment(.center)
                }
                .padding(Spacing.large)
                .frame(maxWidth: .infinity)
                SettingsAction(String(localized: "Hide Code")) { Task { await model.hideCode() } }
            }
        }

        private var devicesSection: some View {
            SettingsSection(String(localized: "Paired iPhones")) {
                ForEach(model.devices) { device in
                    SettingsRow(device.name, detail: model.presence(of: device)) {
                        if model.isConnected(device) { StateDot(Palette.success, label: SharedCopy.connected) }
                        Button(String(localized: "Remove…")) { removing = device }
                    }
                }
                if model.invite == nil {
                    SettingsAction(String(localized: "Pair Another iPhone…")) { Task { await model.showCode() } }
                }
            }
        }

        /// How the iPhone finds this Mac: status, not a choice, as it tries every way by itself.
        private var routesSection: some View {
            SettingsSection(
                String(localized: "How your iPhone connects"),
                footer: String(localized: "This Mac must be awake with \(appName) open.")
            ) {
                ForEach(ConnectionRoute.allCases, id: \.self) { route in
                    SettingsRow(route.title, detail: route.detail, glyph: route.glyph) { standing(of: route) }
                }
                SettingsRow(
                    String(localized: "Keep this Mac awake"),
                    detail: String(localized: "While plugged in. Your iPhone can’t reach it asleep."),
                    glyph: .symbol("moon.zzz")
                ) {
                    Toggle(
                        String(localized: "Keep this Mac awake"),
                        isOn: Binding(get: { model.keepsAwake }, set: { on in Task { await model.setKeepsAwake(on) } })
                    )
                    .settingsSwitch()
                }
            }
        }

        /// Ready, or the way to make it so: home needs nothing more than the pairing.
        @ViewBuilder private func standing(of route: ConnectionRoute) -> some View {
            if route == .home || model.worksAway == true {
                SettingsValue(ConnectionRoute.ready)
            } else if model.worksAway == false {
                Button(model.tailscaleTitle, action: model.openTailscale)
            }
        }
    }

    #Preview("iPhone", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        PhoneSettingsView(
            model: PhoneSettingsViewModel(client: MockClient.demo(), system: PreviewSystemServices()), appName: "App",
            header: SettingsPane.phone.header(appName: "App"))
    }
#endif
