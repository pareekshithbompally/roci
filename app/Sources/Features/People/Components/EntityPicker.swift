import Client
import SwiftUI
import UI

/// A sheet that picks one person, organization or project of a kind (the same as another, or the user in meetings).
struct EntityPicker: View {
    let title: String
    var action = PeopleCopy.choose
    let kind: String
    var excluding: String?
    let client: any BackendClient
    /// The one chosen; nil when cancelled.
    let done: (Entity?) -> Void
    @State private var query = ""
    @State private var found: [Entity]?
    @State private var picked: String?

    var body: some View {
        FormSheet(
            title, action: action, canSubmit: picked != nil, onCancel: { done(nil) },
            onSubmit: { done(found?.first { $0.id == picked }) }
        ) {
            SearchList(
                PeopleCopy.search, query: $query, items: found, empty: PeopleCopy.noMatch, loading: PeopleCopy.loading
            ) { entity in
                Button {
                    picked = entity.id
                } label: {
                    Row(entity.name, systemImage: SessionSymbol.of(entity), isSelected: picked == entity.id) {
                        Text(PeopleCopy.meetingCount(entity.meetings))
                            .font(Typography.figure)
                            .foregroundStyle(Palette.secondaryText)
                    }
                }
                .buttonStyle(.plain)
            }
        }
        .onTypingPause(in: query, waits: found != nil) {
            let typed = query.trimmingCharacters(in: .whitespaces)
            let read = try? await client.findEntities(query: typed, kind: kind, limit: PeopleViewModel.listLimit)
            guard !Task.isCancelled else { return }
            found = (read ?? []).filter { $0.id != excluding }
            if !(found ?? []).contains(where: { $0.id == picked }) { picked = nil }
        }
    }
}
