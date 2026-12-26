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
                pairSection
                if !model.devices.isEmpty { devicesSection }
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

        private var pairSection: some View {
            SettingsSection(
                String(localized: "Pair an iPhone"),
                footer: String(
                    localized:
                        "Your iPhone reaches this Mac over your own Wi-Fi, or through Tailscale when you’re away. \(appName) has to be open here."
                )
            ) {
                if let invite = model.invite {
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
                } else {
                    SettingsAction(String(localized: "Show Code")) { Task { await model.showCode() } }
                }
            }
        }

        private var devicesSection: some View {
            SettingsSection(String(localized: "Paired iPhones")) {
                ForEach(model.devices) { device in
                    SettingsRow(device.name, detail: model.presence(of: device)) {
                        Button(String(localized: "Remove…")) { removing = device }
                    }
                }
            }
        }
    }

    #Preview("iPhone", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        PhoneSettingsView(
            model: PhoneSettingsViewModel(client: MockClient.demo()), appName: "App",
            header: SettingsPane.phone.header(appName: "App"))
    }
#endif
