import Client
import SwiftUI
import UI

/// Add Server: an address, asked for its models before it is saved, so a typo or a stopped server is caught here.
struct AddServerSheet: View {
    let model: ProvidersViewModel
    /// The saved server's id, or nil when cancelled.
    let done: (String?) -> Void
    @State private var address = "http://localhost:"
    @State private var busy = false
    @State private var failure: String?

    var body: some View {
        FormSheet(
            String(localized: "Add Server"), action: String(localized: "Add Server"),
            busyAction: String(localized: "Connecting…"), isBusy: busy, canSubmit: !address.isEmpty,
            isDirty: address != "http://localhost:", failure: failure, onCancel: { done(nil) }, onSubmit: submit
        ) {
            SettingsSection(
                footer: String(
                    localized:
                        "Roci asks the server for its models before saving it, so a typo or a server that isn’t running is caught here."
                )
            ) {
                SettingsRow(String(localized: "Address")) {
                    TextField(String(localized: "Address"), text: $address)
                        .textFieldStyle(.roundedBorder)
                        .frame(width: Layout.settingsField)
                        .accessibilityIdentifier("add-server-address")
                }
            }
        }
    }

    private func submit() {
        busy = true
        Task {
            let result = await model.addServer(address)
            busy = false
            switch result {
            case .success(let id): done(id)
            case .failure(let error): failure = error.sentence
            }
        }
    }
}

/// Add Model: the provider's models not yet added, searchable; a name it doesn't list can still be added.
struct AddModelSheet: View {
    let model: ProvidersViewModel
    let provider: String
    let done: () -> Void
    @State private var query = ""

    var body: some View {
        FormSheet(
            String(localized: "Add Model"), action: String(localized: "Done"), onCancel: done, onSubmit: done
        ) {
            TextField(String(localized: "Search models…"), text: $query)
                .textFieldStyle(.roundedBorder)
            ScrollView {
                VStack(alignment: .leading, spacing: Spacing.small) {
                    if let offered = model.offered {
                        if let failure = model.offeredFailure { FailureNote(failure) }
                        ForEach(matches(offered), id: \.id) { listed in
                            SettingsAction(listed.id) { Task { await model.addModel(listed.id, to: provider) } }
                        }
                        if !typed.isEmpty, !offered.contains(where: { $0.id == typed }), !isSaved(typed) {
                            Text("Not in the provider’s list").font(Typography.section)
                            SettingsAction(String(localized: "Add “\(typed)”")) {
                                Task { await model.addModel(typed, to: provider) }
                            }
                        }
                        if matches(offered).isEmpty, typed.isEmpty {
                            Text(
                                offered.isEmpty
                                    ? String(localized: "Type the model’s name, as Browse Models lists it")
                                    : String(localized: "No models found")
                            )
                            .font(Typography.callout)
                            .foregroundStyle(Palette.secondaryText)
                        }
                    } else {
                        Text("Loading models…").font(Typography.callout).foregroundStyle(Palette.secondaryText)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(height: Layout.sheetListHeight)
        }
        .task { await model.loadOffered(provider) }
    }

    private var typed: String { query.trimmingCharacters(in: .whitespaces) }

    private func isSaved(_ id: String) -> Bool {
        model.row(provider)?.models.contains { $0.id == id } == true
    }

    private func matches(_ offered: [ListedModel]) -> [ListedModel] {
        offered.filter { !isSaved($0.id) && (typed.isEmpty || $0.id.localizedCaseInsensitiveContains(typed)) }
    }
}

/// Rename: a model's display name; empty gives it its own name back.
struct RenameModelSheet: View {
    let saved: ProviderModel
    /// The new name, or nil when cancelled.
    let done: (String?) -> Void
    @State private var name = ""

    var body: some View {
        FormSheet(
            String(localized: "Rename"), action: String(localized: "Save"),
            isDirty: name != (saved.displayName ?? ""), onCancel: { done(nil) }, onSubmit: { done(name) }
        ) {
            TextField(saved.id, text: $name)
                .textFieldStyle(.roundedBorder)
                .accessibilityIdentifier("rename-model")
        }
        .onAppear { name = saved.displayName ?? "" }
    }
}
