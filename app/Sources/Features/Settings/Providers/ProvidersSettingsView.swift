#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Providers: this device, the cloud services, remote Ollama.
    struct ProvidersSettingsView: View {
        @Bindable var model: ProvidersViewModel
        let onDevice: OnDeviceViewModel
        let header: PaneHeader
        /// Opens a page on the pane's navigation stack (a server just added or saved).
        let open: (ProvidersViewModel.Route) -> Void
        @State private var addingServer = false

        var body: some View {
            SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
                SettingsSection(
                    footer: String(
                        localized:
                            "Models that run on this device: private, work offline and cost nothing per use, at the speed of your hardware."
                    )
                ) {
                    SettingsLink(
                        String(localized: "On this device"), glyph: .logo(BrandLogo.provider("on-device")),
                        value: ProvidersViewModel.Route.onDevice)
                }
                SettingsSection(
                    String(localized: "Cloud"),
                    footer: String(
                        localized:
                            "Hosted models, reached with your own API key and paid to the provider per use. The fastest and most capable; your key stays encrypted on this device."
                    )
                ) {
                    ForEach(model.cloud) { row($0) }
                }
                // The second part of the data, this device's scan: the section gated as a first load is (docs/UI.md §6).
                LoadingGate(isLoading: !model.scanned) { show in
                    SettingsSection(String(localized: "OpenAI-Compatible"), footer: serversFooter) {
                        if show == .placeholder { SettingsPlaceholderRows(count: 1) }
                        ForEach(show == .content ? model.settings.servers : []) { server in
                            Button {
                                Task { if let id = await model.save(server: server) { onOpen(.provider(id)) } }
                            } label: {
                                SettingsRow(
                                    server.title, detail: server.serverApp == nil ? nil : server.host,
                                    glyph: .provider(logo: server.logo)
                                ) {
                                    StatusBadge(ProviderWords.status(server), tone: ProviderWords.tone(server))
                                    Chevron()
                                }
                                .contentShape(.rect)
                            }
                            .buttonStyle(.plain)
                        }
                        SettingsAction(String(localized: "Add Server")) { addingServer = true }
                        SettingsAction(
                            String(localized: "Rescan"), isBusy: model.rescanning || !model.scanned,
                            busyTitle: String(localized: "Rescanning…")
                        ) { Task { await model.rescan() } }
                    }
                }
            }
            .navigationDestination(for: ProvidersViewModel.Route.self) { route in
                switch route {
                case .provider(let id):
                    if model.row(id)?.kind == .server {
                        ServerProviderView(model: model, provider: id)
                    } else {
                        CloudProviderView(model: model, provider: id)
                    }
                case .onDevice: OnDeviceView(model: onDevice)
                }
            }
            .sheet(isPresented: $addingServer) {
                AddServerSheet(model: model) { id in
                    addingServer = false
                    if let id { onOpen(.provider(id)) }
                }
            }
            .task { await model.load() }
        }

        private func onOpen(_ route: ProvidersViewModel.Route) { open(route) }

        private var serversFooter: String {
            model.scanned && model.settings.servers.isEmpty
                ? String(
                    localized:
                        "Nothing running? Start Ollama or LM Studio, then rescan, or add a server by its address.")
                : String(localized: "OpenAI-compatible servers, local or hosted.")
        }

        private func row(_ provider: ProviderSetting) -> some View {
            SettingsLink(
                provider.title, glyph: .provider(logo: provider.logo),
                value: ProvidersViewModel.Route.provider(provider.provider)
            ) {
                StatusBadge(ProviderWords.status(provider), tone: ProviderWords.tone(provider))
            }
        }
    }

    /// The chevron a row that opens a page ends with (as `SettingsLink` draws it).
    struct Chevron: View {
        var body: some View {
            Image(systemName: "chevron.right")
                .font(.system(size: IconSize.xSmall))
                .foregroundStyle(Palette.tertiaryText)
        }
    }
#endif
