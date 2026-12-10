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

/// Add Models: the provider's models not yet added, each with a checkbox, searchable; a name it doesn't list can still
/// be ticked. Ticked rows stay in view while the search changes, and the action adds them all.
struct AddModelSheet: View {
    let model: ProvidersViewModel
    let provider: String
    let done: () -> Void
    @State private var query = ""
    /// The ticked ids, in the order ticked.
    @State private var chosen: [String] = []
    @State private var adding = false

    var body: some View {
        FormSheet(
            String(localized: "Add Models"), action: action, busyAction: String(localized: "Adding…"),
            isBusy: adding, canSubmit: !chosen.isEmpty, isDirty: !chosen.isEmpty, failure: model.offeredFailure,
            onCancel: done, onSubmit: add
        ) {
            SearchField(String(localized: "Search models"), text: $query)
            if let offered = model.offered {
                let shown = rows(offered)
                ContentCard {
                    if shown.isEmpty {
                        Text(
                            offered.isEmpty
                                ? String(localized: "Type the model’s name, as Browse Models lists it")
                                : String(localized: "No models found")
                        )
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                    } else {
                        ScrollView {
                            LazyVStack(alignment: .leading, spacing: Spacing.small) {
                                ForEach(Array(shown.enumerated()), id: \.element.id) { index, row in
                                    if index > 0 { Divider() }
                                    ModelCheckRow(
                                        id: row.id, capabilities: row.capabilities, isUnlisted: row.isUnlisted,
                                        isOn: Binding(get: { chosen.contains(row.id) }, set: { tick(row.id, $0) }))
                                }
                            }
                        }
                    }
                }
                .frame(height: Layout.sheetListHeight)
            } else {
                ProgressView(String(localized: "Loading models…"))
                    .controlSize(.small)
                    .frame(maxWidth: .infinity)
                    .frame(height: Layout.sheetListHeight)
            }
        }
        .task { await model.loadOffered(provider) }
    }

    private var action: String {
        chosen.count > 1 ? String(localized: "Add \(chosen.count) Models") : String(localized: "Add Model")
    }

    private var typed: String { query.trimmingCharacters(in: .whitespaces) }

    /// The listed models that match or are ticked, then the ticked or typed names the list doesn't have.
    private func rows(_ offered: [ProviderModel]) -> [(id: String, capabilities: ShownCapabilities, isUnlisted: Bool)] {
        let listed = offered.filter { listed in
            !isSaved(listed.id)
                && (chosen.contains(listed.id) || typed.isEmpty || listed.id.localizedCaseInsensitiveContains(typed))
        }
        let unlisted = (chosen + [typed]).filter { id in
            !id.isEmpty && !isSaved(id) && !offered.contains { $0.id == id }
        }
        return listed.map { ($0.id, $0.capabilities, false) } + Set(unlisted).sorted().map { ($0, .init(), true) }
    }

    private func isSaved(_ id: String) -> Bool {
        model.row(provider)?.models.contains { $0.id == id } == true
    }

    private func tick(_ id: String, _ on: Bool) {
        if on { chosen.append(id) } else { chosen.removeAll { $0 == id } }
    }

    private func add() {
        adding = true
        Task {
            await model.addModels(chosen, to: provider)
            done()
        }
    }
}

/// One model in Add Models on one line: its checkbox and id, then takes → gives · can as icons (or that it isn't listed).
private struct ModelCheckRow: View {
    let id: String
    let capabilities: ShownCapabilities
    let isUnlisted: Bool
    @Binding var isOn: Bool

    var body: some View {
        HStack(spacing: Spacing.medium) {
            Toggle(isOn: $isOn) {
                Text(id).font(Typography.body).foregroundStyle(Palette.primaryText).lineLimit(1).truncationMode(.middle)
            }
            .toggleStyle(.checkbox)
            Spacer(minLength: Spacing.medium)
            if isUnlisted {
                Text(String(localized: "Not in the provider’s list"))
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
            } else {
                CapabilityWords.icons(capabilities)
            }
        }
        .frame(minHeight: Control.small)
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
