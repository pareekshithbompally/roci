#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// An OpenAI-compatible server: its switch and address, the app it is, its key and base URL, and the models it lists.
    struct ServerProviderView: View {
        @Bindable var model: ProvidersViewModel
        let provider: String

        var body: some View {
            if let row = model.row(provider) { content(row) }
        }

        private func content(_ row: ProviderSetting) -> some View {
            SettingsPage(row.title, failure: model.saving.failure) {
                ProviderHeaderCard(model: model, row: row)
                if !row.knownServer {
                    SettingsSection {
                        SettingsRow(String(localized: "Server app")) {
                            Picker(
                                String(localized: "Server app"),
                                selection: .saving(row.serverApp) { await model.setServerApp($0, for: provider) }
                            ) {
                                ForEach(model.settings.serverApps) { Text($0.title).tag(String?.some($0.id)) }
                                Text("Other").tag(String?.none)
                            }
                            .settingsMenu()
                        }
                    }
                }
                SettingsSection(
                    String(localized: "Connection"),
                    footer: String(
                        localized:
                            "Local servers ignore this unless started with a key. Replace it if yours requires one. OpenAI-compatible endpoint of the server on this Mac."
                    )
                ) {
                    SettingsRow(String(localized: "API Key")) {
                        CommitField("local", text: row.apiKey ?? "", secure: true) { key in
                            Task { await model.setKey(key, for: provider) }
                        }
                        .frame(width: Layout.settingsField)
                    }
                    SettingsRow(String(localized: "Base URL")) {
                        CommitField(row.defaultBaseUrl ?? "http://localhost:", text: row.baseUrl ?? "") { url in
                            Task { await model.setBaseURL(url, for: provider) }
                        }
                        .frame(width: Layout.settingsField)
                    }
                }
                // Synced from what the server lists: none until it answers.
                if !row.models.isEmpty {
                    SettingsSection(String(localized: "Models")) {
                        ForEach(row.models) { ProviderModelRow(model: model, provider: provider, saved: $0) }
                    }
                }
            }
        }
    }
#endif
