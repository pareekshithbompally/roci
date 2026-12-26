#if os(macOS)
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

        let model: PersonalizationViewModel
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
                existing == nil ? String(localized: "Add Term") : String(localized: "Edit Term"),
                action: existing == nil ? String(localized: "Add") : String(localized: "Save"),
                isDirty: term != (existing?.term ?? "")
                    || soundsLike != (existing?.soundsLike.joined(separator: ", ") ?? ""), failure: failure,
                leading: existing.map { term in
                    .init(String(localized: "Delete Term"), role: .destructive) { delete(term) }
                },
                onCancel: done, onSubmit: save
            ) {
                SettingsSection(
                    footer: String(
                        localized:
                            "Optional. Other spellings speech recognition writes for this term, usually noticed in past transcripts. Separate them with commas."
                    )
                ) {
                    SettingsRow(String(localized: "Term")) {
                        TextField("Context7", text: $term)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: Layout.settingsField)
                            .accessibilityIdentifier("term-field")
                    }
                    SettingsRow(String(localized: "Sounds Like")) {
                        TextField("contact seven, contact7", text: $soundsLike)
                            .textFieldStyle(.roundedBorder)
                            .frame(width: Layout.settingsField)
                    }
                }
            }
            .onAppear {
                term = existing?.term ?? ""
                soundsLike = existing?.soundsLike.joined(separator: ", ") ?? ""
            }
        }

        private func delete(_ existing: VocabularyTerm) {
            Task {
                await model.change(.deleteTerm(existing.term))
                done()
            }
        }

        private func save() {
            Task {
                failure = await model.change(.saveTerm(previous: existing?.term, term: term, soundsLike: soundsLike))
                if failure == nil { done() }
            }
        }
    }
#endif
