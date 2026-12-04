import Client
import SwiftUI
import UI

/// One provider: its switch, key and base URL, a connection test, and the models chats can use.
struct ProviderDetailView: View {
    @Bindable var model: ProvidersViewModel
    let provider: ProviderCatalog

    var body: some View {
        SettingsPage(provider.title) {
            SettingsSection {
                SettingsRow(String(localized: "Enabled")) {
                    Toggle(
                        "Enabled",
                        isOn: .saving(model.status(of: provider) == .on) { await model.setEnabled($0, for: provider) }
                    )
                    .settingsSwitch()
                    .disabled(model.status(of: provider) == .needsKey)
                }
            }
            SettingsSection(String(localized: "Connection"), footer: connectionFooter) {
                SettingsRow(String(localized: "API Key")) {
                    SecureField("API key", text: $model.key)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                        .onSubmit { Task { await model.saveConnection(for: provider) } }
                }
                if provider.defaultBaseURL != nil {
                    SettingsRow(String(localized: "Base URL")) {
                        TextField("Base URL", text: $model.baseURL)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: Layout.settingsField)
                            .onSubmit { Task { await model.saveConnection(for: provider) } }
                    }
                }
                SettingsRow(testTitle) {
                    if model.test == .checking { ProgressView().controlSize(.small) }
                    Button("Save") { Task { await model.saveConnection(for: provider) } }
                    Button("Test Connection") { Task { await model.testConnection(provider) } }
                        .disabled(model.status(of: provider) == .needsKey)
                }
            }
            SettingsSection(String(localized: "Models")) {
                if model.modelIds(of: provider).isEmpty {
                    SettingsRow(
                        String(localized: "No models yet"),
                        detail: String(localized: "Test the connection, then add models."))
                }
                ForEach(model.modelIds(of: provider), id: \.self) { id in
                    SettingsRow(id) {
                        IconButton("minus.circle", help: String(localized: "Remove model")) {
                            Task { await model.removeModel(id, from: provider) }
                        }
                    }
                }
                SettingsRow(String(localized: "Add Model")) {
                    Menu("Choose") {
                        ForEach(addable, id: \.id) { offered in
                            Button(offered.id) { Task { await model.addModel(offered.id, to: provider) } }
                        }
                    }
                    .settingsMenu()
                    .disabled(addable.isEmpty)
                    if let url = provider.modelsURL { Link("Browse models", destination: url).font(Typography.callout) }
                }
            }
            if let failure = model.failure {
                Text(failure.text).font(Typography.callout).foregroundStyle(Palette.failure)
            }
        }
        .task { await model.open(provider) }
    }

    private var addable: [ListedModel] {
        let saved = Set(model.modelIds(of: provider))
        return model.offered.filter { !saved.contains($0.id) }
    }

    private var testTitle: String {
        switch model.test {
        case .idle: String(localized: "Not tested")
        case .checking: String(localized: "Checking…")
        case .connected(let count): String(localized: "Connected · \(count) models")
        case .failed(let error): error.text
        }
    }

    private var connectionFooter: String {
        String(localized: "Press Return to save the key; it turns the provider on.")
    }
}
