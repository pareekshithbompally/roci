#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Speech & Vocabulary › Languages You Speak: the chosen ones in their order, then the others the speech model takes.
    struct SpokenLanguagesView: View {
        let model: PersonalizationViewModel
        @State private var query = ""

        var body: some View {
            let languages = model.settings.languages
            let lists = LanguageLists(languages, matching: query)
            SettingsPage(PersonalizationWords.languagesTitle, failure: model.saving.failure) {
                SearchField(PersonalizationWords.searchLanguages, text: $query)
            } content: {
                if !lists.spoken.isEmpty || query.isEmpty {
                    SettingsSection(
                        String(localized: "You Speak"),
                        footer: model.settings.speech.map { PersonalizationWords.languages($0.languages, languages) }
                    ) {
                        if lists.spoken.isEmpty { SettingsRow(PersonalizationWords.noneChosen) }
                        ForEach(lists.spoken) { row($0) }
                    }
                }
                if !lists.others.isEmpty {
                    SettingsSection(PersonalizationWords.moreLanguages) { ForEach(lists.others) { row($0) } }
                }
                if lists.isEmpty {
                    SettingsSection { SettingsRow(PersonalizationWords.noLanguagesFound) }
                }
            }
        }

        private func row(_ language: SpokenLanguage) -> some View {
            let name = PersonalizationWords.language(language.code)
            return SettingsRow(
                name,
                detail: language.supported ? nil : PersonalizationWords.unsupportedLanguage
            ) {
                Toggle(
                    name, isOn: .saving(language.spoken) { await model.change(.setLanguageSpoken(language.code, $0)) }
                )
                .settingsSwitch()
            }
        }
    }
#endif
