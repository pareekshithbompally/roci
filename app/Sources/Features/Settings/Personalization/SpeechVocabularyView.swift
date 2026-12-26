#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Personalization › Speech & Vocabulary: the speech model, the languages spoken, how they are written, and the terms.
    struct SpeechVocabularyView: View {
        let model: PersonalizationViewModel
        let defaultModels: DefaultModelsViewModel
        let onDevice: OnDeviceViewModel
        @State private var editing: TermSheet.Target?
        @State private var deleting: VocabularyTerm?

        var body: some View {
            let s = model.settings
            SettingsPage(
                String(localized: "Speech & Vocabulary"), failure: model.saving.failure ?? defaultModels.saving.failure
            ) {
                SettingsSection(
                    footer: String(localized: "Used for meetings and dictation. The same setting as in Default Models.")
                ) {
                    SettingsRow(String(localized: "Speech Model")) {
                        SpeechModelMenu(String(localized: "Speech Model"), model: defaultModels, onDevice: onDevice)
                    }
                }
                if let speech = s.speech {
                    languagesSection(speech)
                    if let script = speech.script { scriptSection(script) }
                    if speech.terms == .boosted { boostSection }
                }
                EditableList(
                    String(localized: "Custom Vocabulary"), footer: PersonalizationWords.terms(s.speech?.terms),
                    items: s.vocabulary, searchPrompt: String(localized: "Search Terms"),
                    addHelp: String(localized: "Add Term"), removeHelp: String(localized: "Remove Term"),
                    matches: { t, q in t.term.localizedCaseInsensitiveContains(q) },
                    onAdd: { editing = .new },
                    onRemove: { deleting = $0 },
                    onOpen: { editing = .edit($0) }
                ) {
                    TableColumn(String(localized: "Term"), value: \.term).width(
                        min: Layout.nameColumn.min, ideal: Layout.nameColumn.ideal)
                    TableColumn(String(localized: "Sounds Like")) {
                        TableDetail($0.soundsLike.joined(separator: ", "))
                    }
                }
            }
            .sheet(item: $editing) { target in TermSheet(model: model, target: target) { editing = nil } }
            .deleteConfirmation(
                $deleting, title: { String(localized: "Delete “\($0.term)”?") },
                message: { _ in String(localized: "Its spellings go too.") }
            ) { term in Task { await model.change(.deleteTerm(term.term)) } }
        }

        /// The languages spoken; a model with one language shows it, with nothing to choose.
        private func languagesSection(_ speech: SpeechModelUse) -> some View {
            SettingsSection(footer: PersonalizationWords.languages(speech.languages, model.settings.languages)) {
                if speech.languages == .fixed {
                    SettingsRow(String(localized: "Language")) {
                        SettingsValue(PersonalizationWords.names(model.settings.languages.filter(\.supported)))
                    }
                } else {
                    SettingsLink(
                        String(localized: "Languages You Speak"), value: PersonalizationViewModel.Route.languages
                    ) {
                        SettingsValue(PersonalizationWords.chosen(model.settings.languages))
                    }
                }
            }
        }

        private func scriptSection(_ script: SpeechScript) -> some View {
            SettingsSection(
                footer: String(
                    localized:
                        "Mixed writes English words in English letters. Native writes every word in the language’s own script."
                )
            ) {
                SettingsRow(String(localized: "Script")) {
                    SegmentedChoice(
                        String(localized: "Script"),
                        selection: .saving(script) { await model.change(.setSpeechScript($0)) },
                        options: SpeechScript.allCases.map { ($0, PersonalizationWords.script($0)) })
                }
            }
        }

        private var boostSection: some View {
            SettingsSection(
                footer: String(
                    localized:
                        "How strongly this model favours your terms. Stronger catches more names but can replace words that were said correctly. Words shown while you speak don’t use it."
                )
            ) {
                SettingsRow(String(localized: "Recognition Boost")) {
                    SegmentedChoice(
                        String(localized: "Recognition Boost"),
                        selection: .saving(model.settings.recognitionBoost) {
                            await model.change(.setRecognitionBoost($0))
                        },
                        options: RecognitionBoost.allCases.map { ($0, PersonalizationWords.boost($0)) })
                }
            }
        }
    }
#endif
