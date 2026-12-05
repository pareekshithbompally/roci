import Client
import SwiftUI
import UI

/// A cloud provider (or remote Ollama): its switch, key and base URL, the connection's status and test, and the models
/// the app's pickers offer from it.
struct CloudProviderView: View {
    @Bindable var model: ProvidersViewModel
    let provider: String
    @State private var key = ""
    @State private var baseURL = ""
    @State private var addingModel = false

    var body: some View {
        if let row = model.row(provider) { content(row) }
    }

    private func content(_ row: ProviderSetting) -> some View {
        SettingsPage(row.title, failure: model.saving.failure) {
            ProviderHeaderCard(model: model, row: row)
            SettingsSection(String(localized: "Connection"), footer: ProviderWords.connectionFooter(row)) {
                SettingsRow(String(localized: "API Key")) {
                    SecureField(String(localized: "Insert API Key"), text: $key)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                        .onSubmit { Task { await model.setKey(key, for: provider) } }
                        .accessibilityIdentifier("provider-key")
                }
                if row.editsBaseUrl {
                    SettingsRow(String(localized: "Base URL")) {
                        TextField(row.defaultBaseUrl ?? "https://", text: $baseURL)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: Layout.settingsField)
                            .onSubmit { Task { await model.setBaseURL(baseURL, for: provider) } }
                            .accessibilityIdentifier("provider-base-url")
                    }
                }
                if row.testable {
                    let (text, tone) = ProviderWords.check(row, testing: model.testing == provider)
                    SettingsRow(String(localized: "Status")) { StatusBadge(text, tone: tone) }
                    SettingsAction(
                        String(localized: "Test Connection"), isBusy: model.testing == provider,
                        busyTitle: String(localized: "Checking…")
                    ) { Task { await saveFieldsThenTest() } }
                }
            }
            SettingsSection(
                String(localized: "Models"),
                footer: String(localized: "Models you add here appear in Roci’s model pickers.")
            ) {
                ForEach(row.models) { ProviderModelRow(model: model, provider: provider, saved: $0) }
                SettingsAction(String(localized: "Add Model")) { addingModel = true }
                if let url = row.browseUrl {
                    SettingsAction(String(localized: "Browse Models")) { NSWorkspace.shared.open(url) }
                }
            }
        }
        .sheet(isPresented: $addingModel) {
            AddModelSheet(model: model, provider: provider) { addingModel = false }
        }
        .task(id: provider) {
            key = row.apiKey ?? ""
            baseURL = row.baseUrl ?? ""
        }
    }

    /// Test checks what's typed: a key or URL not yet saved is saved first.
    private func saveFieldsThenTest() async {
        await model.setKey(key, for: provider)
        if model.row(provider)?.editsBaseUrl == true { await model.setBaseURL(baseURL, for: provider) }
        await model.test(provider)
    }
}

/// A provider page's header card: its logo and name, `host:port` for a server, and its switch.
struct ProviderHeaderCard: View {
    let model: ProvidersViewModel
    let row: ProviderSetting

    var body: some View {
        SettingsSection {
            SettingsRow(
                row.title, detail: row.serverApp == nil ? nil : row.host, glyph: .logo(BrandLogo.provider(row.logo))
            ) {
                Toggle(
                    String(localized: "Enable \(row.title)"),
                    isOn: .saving(row.active) { await model.setEnabled($0, for: row.provider) }
                )
                .settingsSwitch()
                .accessibilityIdentifier("provider-enabled")
            }
        }
    }
}

/// One saved model: its name, its features as chips (a guess dimmed), and its ⋯ menu.
struct ProviderModelRow: View {
    let model: ProvidersViewModel
    let provider: String
    let saved: ProviderModel
    @State private var renaming = false
    @State private var removing = false

    var body: some View {
        SettingsRow(saved.name, detail: chips, glyph: .logo(BrandLogo.provider(provider))) {
            Menu {
                Button(String(localized: "Rename…")) { renaming = true }
                Divider()
                ForEach(ProviderWords.correctable, id: \.self) { feature in
                    Toggle(
                        ProviderWords.feature(feature),
                        isOn: .saving(has(feature)) { _ in await model.toggle(feature, of: saved, on: provider) })
                }
                Divider()
                Button(String(localized: "Remove Model…"), role: .destructive) { removing = true }
            } label: {
                Image(systemName: "ellipsis")
            }
            .menuStyle(.borderlessButton)
            .menuIndicator(.hidden)
            .fixedSize()
            .accessibilityLabel(String(localized: "Model options"))
        }
        .sheet(isPresented: $renaming) {
            RenameModelSheet(saved: saved) { name in
                renaming = false
                if let name { Task { await model.rename(saved.id, of: provider, to: name) } }
            }
        }
        .confirmationDialog(
            String(localized: "Remove \(saved.name)?"), isPresented: $removing, titleVisibility: .visible
        ) {
            Button(String(localized: "Remove"), role: .destructive) {
                Task { await model.removeModel(saved.id, from: provider) }
            }
        } message: {
            Text("It leaves your model pickers. You can add it again any time.")
        }
    }

    private func has(_ feature: ModelFeature) -> Bool {
        saved.features.contains { $0.feature == feature }
    }

    /// The features in one line; a guessed one says so.
    private var chips: String? {
        let names = saved.features.map { shown in
            ProviderWords.feature(shown.feature) + (shown.guessed ? String(localized: " (estimated)") : "")
        }
        return names.isEmpty ? nil : names.joined(separator: " · ")
    }
}
