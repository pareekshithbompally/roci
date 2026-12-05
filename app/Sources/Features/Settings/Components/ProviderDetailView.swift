import Client
import SwiftUI
import UI

/// One provider: its switch, key and base URL, a connection test, and the models chats can use.
struct ProviderDetailView: View {
    @Bindable var model: ProvidersViewModel
    let provider: String

    var body: some View {
        if let row = model.row(provider) {
            content(row)
        }
    }

    private func content(_ row: ProviderSetting) -> some View {
        SettingsPage(row.title) {
            SettingsSection {
                SettingsRow(String(localized: "Enable \(row.title)")) {
                    Toggle(
                        "Enabled", isOn: .saving(row.active) { await model.setEnabled($0, for: provider) }
                    )
                    .settingsSwitch()
                }
            }
            SettingsSection(String(localized: "Connection")) {
                SettingsRow(String(localized: "API Key")) {
                    SecureField("Insert API Key", text: $model.key)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                        .onSubmit { Task { await model.saveKey(for: provider) } }
                }
                if row.editsBaseUrl {
                    SettingsRow(String(localized: "Base URL")) {
                        TextField(row.defaultBaseUrl ?? "", text: $model.baseURL)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: Layout.settingsField)
                            .onSubmit { Task { await model.saveBaseURL(for: provider) } }
                    }
                }
                if row.testable {
                    SettingsRow(testTitle(row)) {
                        if model.test == .checking { ProgressView().controlSize(.small) }
                        Button("Test Connection") { Task { await model.testConnection(provider) } }
                    }
                }
            }
            SettingsSection(String(localized: "Models")) {
                ForEach(row.models) { saved in
                    SettingsRow(saved.name) {
                        IconButton("minus.circle", help: String(localized: "Remove Model")) {
                            Task { await model.removeModel(saved.id, from: provider) }
                        }
                    }
                }
                if row.kind != .server {
                    SettingsRow(String(localized: "Add Model")) {
                        Menu("Choose") {
                            ForEach(addable(row), id: \.id) { offered in
                                Button(offered.id) { Task { await model.addModel(offered.id, to: provider) } }
                            }
                        }
                        .settingsMenu()
                        .disabled(addable(row).isEmpty)
                        if let url = row.browseUrl { Link("Browse Models", destination: url).font(Typography.callout) }
                    }
                }
            }
            if let failure = model.saving.failure { FailureNote(failure) }
        }
        .task { await model.open(provider) }
    }

    private func addable(_ row: ProviderSetting) -> [ListedModel] {
        let saved = Set(row.models.map(\.id))
        return model.offered.filter { !saved.contains($0.id) }
    }

    private func testTitle(_ row: ProviderSetting) -> String {
        if model.test == .checking { return String(localized: "Checking…") }
        guard let check = row.check else { return String(localized: "Not tested") }
        if check.ok { return String(localized: "Connected · \(check.models ?? 0) models") }
        return switch check.failure {
        case .unauthorized: String(localized: "Authentication failed: API key is required or invalid for \(row.title)")
        case .forbidden: String(localized: "Access forbidden: Check your API key permissions for \(row.title)")
        case .notFound:
            String(localized: "Models endpoint not found for \(row.title). Check the base URL configuration.")
        case .network(let url):
            String(
                localized:
                    "Cannot connect to \(row.title) at \(url). Please check that the service is running and accessible."
            )
        case .other(let message): message
        case nil: String(localized: "Failed")
        }
    }
}
