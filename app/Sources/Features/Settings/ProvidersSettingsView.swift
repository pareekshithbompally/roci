import Client
import SwiftUI
import UI

/// Settings › Providers: cloud providers and servers with their status; one opens to its connection and models.
struct ProvidersSettingsView: View {
    @Bindable var model: ProvidersViewModel
    let header: PaneHeader

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
            SettingsSection(
                String(localized: "Cloud"),
                footer: String(
                    localized:
                        "Hosted models, reached with your own API key and paid to the provider per use. The fastest and most capable; your key stays encrypted on this device."
                )
            ) {
                if model.settings.providers.isEmpty, !model.saving.isLoaded { SettingsPlaceholderRows(count: 6) }
                ForEach(model.settings.providers) { row($0) }
            }
            SettingsSection(
                String(localized: "OpenAI-Compatible"),
                footer: String(localized: "OpenAI-compatible servers, local or hosted.")
            ) {
                // The second part of the data: placeholders until this device's scan, then the rows once.
                Group {
                    ForEach(model.settings.servers) { row($0) }
                    if model.settings.servers.isEmpty, !model.scanned { SettingsPlaceholderRows(count: 1) }
                }
                .loading(!model.scanned)
                SettingsRow(String(localized: "Rescan")) {
                    Button("Rescan") { Task { await model.rescan() } }
                        .disabled(!model.scanned)
                }
            }
        }
        .navigationDestination(for: String.self) { ProviderDetailView(model: model, provider: $0) }
        .task { await model.load() }
    }

    private func row(_ provider: ProviderSetting) -> some View {
        SettingsLink(provider.title, glyph: .logo(BrandLogo.provider(provider.logo)), value: provider.provider) {
            StatusBadge(ProviderStatusText.title(provider.status), tone: ProviderStatusText.tone(provider))
        }
    }
}

/// A provider's status in words and colour.
enum ProviderStatusText {
    static func title(_ status: ProviderStatus) -> String {
        switch status {
        case .off: String(localized: "Off")
        case .needsKey: String(localized: "Needs key")
        case .needsBaseUrl: String(localized: "Needs address")
        case .cantConnect: String(localized: "Can't connect")
        case .on: String(localized: "On")
        case .notRunning: String(localized: "Not running")
        case .models(let count): String(localized: "\(count) models")
        }
    }

    static func tone(_ provider: ProviderSetting) -> StatusBadge.Tone {
        switch provider.status {
        case .on: .success
        case .models: provider.active ? .success : .neutral
        case .off, .needsKey, .needsBaseUrl, .cantConnect, .notRunning: .neutral
        }
    }
}
