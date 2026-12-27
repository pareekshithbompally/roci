import Client

/// Languages You Speak as both apps list it: the chosen ones in their order, then the others by name.
struct LanguageLists {
    let spoken: [SpokenLanguage]
    let others: [SpokenLanguage]

    var isEmpty: Bool { spoken.isEmpty && others.isEmpty }

    /// `query` narrows both to the names that hold it.
    init(_ languages: [SpokenLanguage], matching query: String) {
        let found = languages.filter {
            query.isEmpty || PersonalizationWords.language($0.code).localizedCaseInsensitiveContains(query)
        }
        spoken = found.filter(\.spoken)
        others = found.filter { !$0.spoken }
            .sorted { PersonalizationWords.language($0.code) < PersonalizationWords.language($1.code) }
    }
}
