#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// A speech model that is here, every one laid out alike: to use it, its script, your languages, then the others.
    struct SpeechModelPage: View {
        let model: PhoneSpeechViewModel
        let id: String
        @State private var query = ""

        var body: some View {
            if let speech = model.models.first(where: { $0.id == id }) {
                Page(title: speech.name) { page(speech) }
                    .navigationBarTitleDisplayMode(.inline)
            }
        }

        /// A model with one language has nothing to search.
        @ViewBuilder private func page(_ speech: PhoneSpeechModel) -> some View {
            if speech.languagesUse == .fixed {
                form(speech)
            } else {
                form(speech).searchable(text: $query, prompt: PersonalizationWords.searchLanguages)
            }
        }

        private func form(_ speech: PhoneSpeechModel) -> some View {
            Form {
                if query.isEmpty {
                    useSection(speech)
                    if let script = speech.script { scriptSection(script) }
                }
                if speech.languagesUse == .fixed { ownLanguage(speech) } else { languages(speech) }
            }
            .groupedCards()
        }

        /// Another model takes its place; it is never just turned off.
        private func useSection(_ speech: PhoneSpeechModel) -> some View {
            Section {
                if speech.isChosen {
                    LabeledContent(PhoneSpeechCopy.inUse) { DoneMark(PhoneSpeechCopy.inUse) }
                } else {
                    Button(PhoneSpeechCopy.useModel) { Task { await model.choose(speech) } }
                }
            }
        }

        private func scriptSection(_ script: SpeechScript) -> some View {
            Section {
                Picker(PersonalizationWords.script, selection: chosen(script)) {
                    ForEach(SpeechScript.allCases, id: \.self) { Text(PersonalizationWords.script($0)).tag($0) }
                }
            } footer: {
                Text(PersonalizationWords.scriptNote)
            }
        }

        private func ownLanguage(_ speech: PhoneSpeechModel) -> some View {
            Section {
                ForEach(speech.languages.filter(\.supported)) { Text(PersonalizationWords.language($0.code)) }
            } header: {
                Text(PhoneSpeechCopy.language)
            } footer: {
                Text(PhoneSpeechCopy.languagesNote(speech))
            }
        }

        @ViewBuilder private func languages(_ speech: PhoneSpeechModel) -> some View {
            let lists = LanguageLists(speech.languages, matching: query)
            if !lists.spoken.isEmpty || query.isEmpty {
                Section {
                    if lists.spoken.isEmpty {
                        Text(PersonalizationWords.noneChosen).foregroundStyle(Palette.secondaryText)
                    }
                    ForEach(lists.spoken) { row($0) }
                } header: {
                    Text(PersonalizationWords.languagesTitle)
                } footer: {
                    Text(PhoneSpeechCopy.languagesNote(speech))
                }
            }
            if !lists.others.isEmpty {
                Section {
                    ForEach(lists.others) { row($0) }
                } header: {
                    Text(PersonalizationWords.moreLanguages)
                } footer: {
                    if speech.isBuiltIn { Text(PhoneSpeechCopy.builtInNote) }
                }
            }
            if lists.isEmpty { Text(PersonalizationWords.noLanguagesFound).foregroundStyle(Palette.secondaryText) }
        }

        private func row(_ language: SpokenLanguage) -> some View {
            Toggle(isOn: spoken(language)) {
                Text(PersonalizationWords.language(language.code))
                if !language.supported { Text(PersonalizationWords.unsupportedLanguage) }
            }
            .tint(Palette.accent)
        }

        private func chosen(_ script: SpeechScript) -> Binding<SpeechScript> {
            Binding(get: { script }, set: { new in Task { await model.setScript(new) } })
        }

        private func spoken(_ language: SpokenLanguage) -> Binding<Bool> {
            Binding(get: { language.spoken }, set: { on in Task { await model.setSpoken(language, on) } })
        }
    }

    #Preview("Speech model") {
        NavigationStack { SpeechModelPage(model: .sample(), id: "indic") }
    }
#endif
