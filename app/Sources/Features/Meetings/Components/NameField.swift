import Client
import SwiftUI
import UI

/// A field for a name, with the people and projects known by what is typed under it.
struct NameField: View {
    let prompt: String
    @Bindable var search: NameSearch
    /// The names not to offer: those already there.
    let taken: [String]
    /// Offers what is typed as a new name too.
    var addsNew = false
    let choose: (String) -> Void

    var body: some View {
        let suggestions = search.suggestions(without: taken)
        VStack(alignment: .leading, spacing: Spacing.small) {
            TextField(prompt, text: $search.query)
                .textFieldStyle(.roundedBorder)
                .onSubmit { choose(search.typed) }
                .task(id: search.query) {
                    try? await Task.sleep(for: Motion.searchDebounce)
                    guard !Task.isCancelled else { return }
                    await search.search()
                }
            VStack(spacing: .zero) {
                ForEach(suggestions) { entity in
                    row(entity.name, systemImage: SessionSymbol.of(entity), name: entity.name)
                }
                if addsNew, !search.typed.isEmpty,
                    !suggestions.contains(where: { NameSearch.isSame($0.name, search.typed) })
                {
                    row(MeetingCopy.add(search.typed), systemImage: "plus", name: search.typed)
                }
            }
        }
    }

    private func row(_ title: String, systemImage: String, name: String) -> some View {
        Button {
            choose(name)
        } label: {
            Row(title, systemImage: systemImage, size: .compact)
        }
        .buttonStyle(.plain)
    }
}
