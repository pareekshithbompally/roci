#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// A cloud provider: its switch and key, the connection's status and test.
    struct CloudProviderView: View {
        @Bindable var model: ProvidersViewModel
        let provider: String
        @State private var addingModel = false
        @Environment(\.openURL) private var openURL

        var body: some View {
            if let row = model.row(provider) { content(row) }
        }

        private func content(_ row: ProviderSetting) -> some View {
            SettingsPage(row.title, failure: model.saving.failure) {
                ProviderHeaderCard(model: model, row: row)
                SettingsSection(String(localized: "Connection"), footer: ProviderWords.connectionFooter(row)) {
                    SettingsRow(String(localized: "API Key")) {
                        CommitField(String(localized: "Insert API Key"), text: row.apiKey ?? "", secure: true) { key in
                            Task { await model.setKey(key, for: provider) }
                        }
                        .frame(width: Layout.settingsField)
                        .accessibilityIdentifier("provider-key")
                    }
                    if row.testable {
                        let (text, tone) = ProviderWords.check(row, testing: model.testing == provider)
                        SettingsRow(String(localized: "Status")) { StatusBadge(text, tone: tone) }
                        SettingsAction(
                            String(localized: "Test Connection"), isBusy: model.testing == provider,
                            busyTitle: String(localized: "Checking…")
                        ) { Task { await model.test(provider) } }
                    }
                }
                SettingsSection(
                    String(localized: "Models"),
                    footer: String(localized: "Models you add here appear in Roci’s model pickers.")
                ) {
                    ForEach(row.models) { ProviderModelRow(model: model, provider: provider, saved: $0) }
                    SettingsAction(String(localized: "Add Model")) { addingModel = true }
                    if let url = row.browseUrl {
                        SettingsAction(String(localized: "Browse Models")) { openURL(url) }
                    }
                }
            }
            .sheet(isPresented: $addingModel) {
                AddModelSheet(model: model, provider: provider) { addingModel = false }
            }
        }

    }

    /// A provider page's header card: its logo and name, `host:port` for a server, and its switch.
    struct ProviderHeaderCard: View {
        let model: ProvidersViewModel
        let row: ProviderSetting

        var body: some View {
            SettingsSection {
                SettingsRow(
                    row.title, detail: row.serverApp == nil ? nil : row.host, glyph: .provider(logo: row.logo)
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

    /// One saved model: its name, its capabilities on a grey line (takes → gives · can), and its ⋯ menu.
    struct ProviderModelRow: View {
        let model: ProvidersViewModel
        let provider: String
        let saved: ProviderModel
        @State private var renaming = false
        @State private var removing = false

        var body: some View {
            SettingsRow(
                saved.name, detail: CapabilityWords.line(saved.capabilities), glyph: .logo(BrandLogo.provider(provider))
            ) {
                Menu {
                    Button(String(localized: "Rename…")) { renaming = true }
                    Divider()
                    ForEach(sections, id: \.title) { section in
                        Section(section.title) {
                            ForEach(section.toggles, id: \.self) { toggle in
                                Toggle(
                                    CapabilityWords.title(toggle.capability),
                                    isOn: .saving(toggle.on) { _ in await model.toggle(toggle, of: saved, on: provider)
                                    })
                            }
                        }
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

        /// Rust's corrections in its order, grouped under Takes, Gives and Can.
        private var sections: [(title: String, toggles: [CapabilityToggle])] {
            saved.corrections.reduce(into: []) { sections, toggle in
                let title = CapabilityWords.section(toggle.capability)
                if sections.last?.title == title {
                    sections[sections.count - 1].toggles.append(toggle)
                } else {
                    sections.append((title, [toggle]))
                }
            }
        }
    }
#endif
