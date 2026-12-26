#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// How a provider is reached, cloud or server: its key, a server's address, and whether the last test reached it.
    struct ProviderConnectionSection: View {
        let model: ProvidersViewModel
        let row: ProviderSetting

        var body: some View {
            SettingsSection(
                String(localized: "Connection"), footer: ProviderWords.connectionHelp(row),
                failure: ProviderWords.failure(row)
            ) {
                SettingsRow(String(localized: "API Key")) {
                    CommitField(keyPrompt, text: row.apiKey ?? "", secure: true) { key in
                        Task { await model.setKey(key, for: row.provider) }
                    }
                    .frame(width: Layout.settingsField)
                    .accessibilityIdentifier("provider-key")
                }
                if row.kind == .server {
                    SettingsRow(String(localized: "Base URL")) {
                        CommitField(row.defaultBaseUrl ?? AddServerSheet.addressStart, text: row.baseUrl ?? "") { url in
                            Task { await model.setBaseURL(url, for: row.provider) }
                        }
                        .frame(width: Layout.settingsField)
                    }
                }
                if row.testable { test }
            }
        }

        @ViewBuilder private var test: some View {
            let isTesting = model.testing.contains(row.provider)
            let (text, tone) = ProviderWords.check(row, testing: isTesting)
            SettingsRow(String(localized: "Status")) {
                StatusBadge(text, tone: tone)
                    .contentTransition(.opacity)
                    .motion(value: text)
            }
            SettingsAction(
                String(localized: "Test Connection"), isBusy: isTesting, busyTitle: String(localized: "Checking…")
            ) { Task { await model.test(row.provider) } }
        }

        private var keyPrompt: String {
            row.needsKey ? String(localized: "Insert API Key") : String(localized: "Optional")
        }
    }
#endif
