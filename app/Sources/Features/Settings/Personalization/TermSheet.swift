import Client
import SwiftUI
import UI

/// Add or edit one vocabulary term and the spellings speech recognition writes for it.
struct TermSheet: View {
    enum Target: Identifiable {
        case new
        case edit(VocabularyTerm)
        var id: String {
            switch self {
            case .new: "+new"
            case .edit(let t): t.term
            }
        }
    }

    /// Saves a change, and says why when it wasn't.
    let change: @MainActor (PersonalizationChange) async -> String?
    let target: Target
    let done: () -> Void
    @State private var term = ""
    @State private var soundsLike = ""
    @State private var failure: String?

    private var existing: VocabularyTerm? {
        if case .edit(let t) = target { return t }
        return nil
    }

    var body: some View {
        FormSheet(
            existing == nil ? PersonalizationWords.addTerm : String(localized: "Edit Term"),
            action: existing == nil ? String(localized: "Add") : String(localized: "Save"),
            canSubmit: !term.trimmingCharacters(in: .whitespaces).isEmpty,
            isDirty: term != (existing?.term ?? "")
                || soundsLike != (existing?.soundsLike.joined(separator: ", ") ?? ""), failure: failure,
            leading: existing.map { term in
                .init(String(localized: "Delete Term"), role: .destructive) { delete(term) }
            },
            onCancel: done, onSubmit: save
        ) {
            fields
        }
        .onAppear {
            term = existing?.term ?? ""
            soundsLike = existing?.soundsLike.joined(separator: ", ") ?? ""
        }
    }

    #if os(macOS)
        private var fields: some View {
            SettingsSection(
                footer: String(
                    localized:
                        "Optional. Other spellings speech recognition writes for this term, usually noticed in past transcripts. Separate them with commas."
                )
            ) {
                SettingsRow(String(localized: "Term")) {
                    TextField("Context7", text: $term).accessibilityIdentifier("term-field")
                        .textFieldStyle(.roundedBorder).frame(width: Layout.settingsField)
                }
                SettingsRow(String(localized: "Sounds Like")) {
                    TextField("contact seven, contact7", text: $soundsLike)
                        .textFieldStyle(.roundedBorder).frame(width: Layout.settingsField)
                }
            }
        }
    #else
        @FocusState private var isNaming: Bool

        @ViewBuilder private var fields: some View {
            Section {
                TextField(String(localized: "Name or word"), text: $term)
                    .focused($isNaming)
                    .accessibilityIdentifier("term-field")
                    .onAppear { isNaming = existing == nil }
            }
            .autocorrectionDisabled()
            Section {
                TextField(String(localized: "contact seven, contact7"), text: $soundsLike, axis: .vertical)
                    .textInputAutocapitalization(.never)
            } header: {
                Text("Sounds Like")
            } footer: {
                Text("Optional. How it gets misheard, with commas between.")
            }
            .autocorrectionDisabled()
        }
    #endif

    private func delete(_ existing: VocabularyTerm) {
        Task {
            _ = await change(.deleteTerm(existing.term))
            done()
        }
    }

    private func save() {
        Task {
            failure = await change(.saveTerm(previous: existing?.term, term: term, soundsLike: soundsLike))
            if failure == nil { done() }
        }
    }
}
