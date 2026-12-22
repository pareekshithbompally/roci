import Client
import SwiftUI
import UI

/// A field for a name, the system's suggestions under it: the people and projects known by what is typed.
struct NameField: View {
    let prompt: String
    @Bindable var search: NameSearch
    /// The names not to offer: those already there.
    var taken: [String] = []

    var body: some View {
        TextField(prompt, text: $search.query)
            .textFieldStyle(.roundedBorder)
            .textInputSuggestions(search.suggestions(without: taken + [search.typed])) { entity in
                Label(entity.name, systemImage: SessionSymbol.of(entity)).textInputCompletion(entity.name)
            }
            .task(id: search.query) {
                try? await Task.sleep(for: Motion.searchDebounce)
                guard !Task.isCancelled else { return }
                await search.search()
            }
    }
}
