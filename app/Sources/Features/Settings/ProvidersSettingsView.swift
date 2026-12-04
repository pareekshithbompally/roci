import Client
import SwiftUI
import UI

/// Settings › Providers: the providers with their status; one opens to its connection and models.
struct ProvidersSettingsView: View {
    @Bindable var model: ProvidersViewModel
    let header: PaneHeader

    var body: some View {
        NavigationStack {
            SettingsPage(header: header) {
                SettingsSection(
                    String(localized: "Online Providers"),
                    footer: String(localized: "Keys are kept in the Keychain-sealed database on this Mac.")
                ) {
                    ForEach(ProviderCatalog.all) { provider in
                        NavigationLink(value: provider) {
                            SettingsRow(provider.title, glyph: .art(Art.logo(BrandLogo.provider(provider.id)))) {
                                StatusBadge(statusTitle(provider), tone: tone(provider))
                                Image(systemName: "chevron.right")
                                    .font(.system(size: IconSize.xSmall))
                                    .foregroundStyle(Palette.tertiaryText)
                            }
                            .contentShape(.rect)
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .navigationDestination(for: ProviderCatalog.self) { ProviderDetailView(model: model, provider: $0) }
        }
        .task { await model.load() }
    }

    private func statusTitle(_ provider: ProviderCatalog) -> String {
        switch model.status(of: provider) {
        case .on: String(localized: "On")
        case .off: String(localized: "Off")
        case .needsKey: String(localized: "Needs key")
        }
    }

    private func tone(_ provider: ProviderCatalog) -> StatusBadge.Tone {
        switch model.status(of: provider) {
        case .on: .success
        case .off, .needsKey: .neutral
        }
    }
}
