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
            let spoken = languages.filter { $0.spoken && matches($0) }
            let others = languages.filter { !$0.spoken && matches($0) }
                .sorted { PersonalizationWords.language($0.code) < PersonalizationWords.language($1.code) }
            SettingsPage(String(localized: "Languages You Speak"), failure: model.saving.failure) {
                SearchField(String(localized: "Search Languages"), text: $query)
            } content: {
                if !spoken.isEmpty || query.isEmpty {
                    SettingsSection(
                        String(localized: "You Speak"),
                        footer: model.settings.speech.map { PersonalizationWords.languages($0.languages, languages) }
                    ) {
                        if spoken.isEmpty { SettingsRow(String(localized: "None chosen")) }
                        ForEach(spoken) { row($0) }
                    }
                }
                if !others.isEmpty {
                    SettingsSection(String(localized: "Other languages")) { ForEach(others) { row($0) } }
                }
                if spoken.isEmpty && others.isEmpty {
                    SettingsSection { SettingsRow(String(localized: "No languages found")) }
                }
            }
        }

        private func row(_ language: SpokenLanguage) -> some View {
            let name = PersonalizationWords.language(language.code)
            return SettingsRow(
                name,
                detail: language.supported ? nil : String(localized: "The chosen speech model can’t do this language")
            ) {
                Toggle(
                    name, isOn: .saving(language.spoken) { await model.change(.setLanguageSpoken(language.code, $0)) }
                )
                .settingsSwitch()
            }
        }

        private func matches(_ language: SpokenLanguage) -> Bool {
            query.isEmpty || PersonalizationWords.language(language.code).localizedCaseInsensitiveContains(query)
        }
    }
#endif
