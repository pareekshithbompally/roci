import Client
import SwiftUI
import UI

/// Speech & Vocabulary › Languages You Speak: the chosen ones in their order, then the others the speech model takes.
struct SpokenLanguagesView: View {
    let model: PersonalizationViewModel
    @State private var query = ""

    var body: some View {
        let languages = model.settings.languages
        let spoken = languages.filter(\.spoken)
        let others = languages.filter { !$0.spoken && matches($0) }
            .sorted { PersonalizationWords.language($0.code) < PersonalizationWords.language($1.code) }
        SettingsPage(String(localized: "Languages You Speak"), failure: model.saving.failure) {
            if !spoken.isEmpty {
                SettingsSection(
                    String(localized: "You Speak"),
                    footer: model.settings.speech.flatMap { PersonalizationWords.languages($0.languages, languages) }
                ) {
                    ForEach(spoken) { row($0) }
                }
            }
            SearchField(String(localized: "Search Languages"), text: $query)
            SettingsSection(String(localized: "Other Languages")) {
                ForEach(others) { row($0) }
            }
        }
    }

    private func row(_ language: SpokenLanguage) -> some View {
        let name = PersonalizationWords.language(language.code)
        return SettingsRow(
            name, detail: language.supported ? nil : String(localized: "The chosen speech model can’t do this language")
        ) {
            Toggle(name, isOn: .saving(language.spoken) { await model.speak(language.code, $0) }).settingsSwitch()
        }
    }

    private func matches(_ language: SpokenLanguage) -> Bool {
        query.isEmpty || PersonalizationWords.language(language.code).localizedCaseInsensitiveContains(query)
    }
}
