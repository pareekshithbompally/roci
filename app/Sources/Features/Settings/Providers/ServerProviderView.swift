#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// An OpenAI-compatible server: its switch, its app, its connection once it is added, and the models it lists.
    struct ServerProviderView: View {
        @Bindable var model: ProvidersViewModel
        let provider: String

        var body: some View {
            if let row = model.row(provider) { content(row) }
        }

        private func content(_ row: ProviderSetting) -> some View {
            SettingsPage(row.title, failure: model.saving.failure) {
                ProviderHeaderCard(model: model, row: row)
                SettingsSection(
                    footer: row.saved ? nil : String(localized: "Found on this Mac. Switch it on to use it.")
                ) {
                    SettingsRow(String(localized: "Server app")) { serverApp(row) }
                }
                if row.saved { ProviderConnectionSection(model: model, row: row) }
                // Synced from what the server lists: none until it answers.
                if !row.models.isEmpty {
                    SettingsSection(String(localized: "Models")) {
                        ForEach(row.models) { saved in
                            if row.saved {
                                ProviderModelRow(model: model, provider: provider, saved: saved)
                            } else {
                                SettingsRow(saved.name, detail: CapabilityWords.line(saved.capabilities))
                            }
                        }
                    }
                }
            }
        }

        /// What Roci knows it to be; a choice only for a saved server whose answers don't tell.
        @ViewBuilder private func serverApp(_ row: ProviderSetting) -> some View {
            if row.appIsProven || !row.saved {
                let app = model.settings.serverApps.first { $0.id == row.serverApp }
                SettingsValue(app?.title ?? String(localized: "Other"))
            } else {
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
#endif
