import SwiftUI

/// A paged list's rows drawn by its `ListPhase`, inside the host's scroll view (`PinnedScrollColumn`,
/// `DestinationPage`), whose `loadsMore` takes `ListPhase.paging`: placeholders on first load, the rows, placeholder
/// rows under them while the next page loads, the empty or no-match note, and the failure note over any rows.
public struct PhasedList<Rows: View>: View {
    private let phase: ListPhase
    private let empty: ListNote
    private let noMatch: ListNote
    private let rows: Rows

    public init(_ phase: ListPhase, empty: ListNote, noMatch: ListNote, @ViewBuilder rows: () -> Rows) {
        self.phase = phase
        self.empty = empty
        self.noMatch = noMatch
        self.rows = rows()
    }

    @ViewBuilder public var body: some View {
        switch phase {
        case .firstLoad:
            PlaceholderRows()
        case .loaded:
            rows
        case .loadingMore:
            rows
            PlaceholderRows()
        case .empty:
            empty
        case .noMatch:
            noMatch
        case .failed(let message):
            FailureNote(message)
            rows
        }
    }
}

#Preview("Phased list", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewTall)) {
    let rows = ForEach(["Weekly standup", "Launch checklist"], id: \.self) { Row($0, systemImage: "bubble.left") }
    let empty = ListNote("No dictations yet", systemImage: "mic", message: "Hold the shortcut and speak.")
    let noMatch = ListNote("No results", systemImage: "magnifyingglass", message: "Try other words.")
    let quiet = ListNote("No recordings or chats yet")
    let phases: [(String, ListPhase, ListNote)] = [
        ("First load", .firstLoad, empty), ("Loaded", .loaded, empty), ("Loading more", .loadingMore, empty),
        ("Empty", .empty, empty), ("Empty, quiet", .empty, quiet), ("No match", .noMatch, empty),
        ("Failed", .failed("Couldn’t load the list."), empty),
    ]
    LazyVGrid(columns: Array(repeating: GridItem(alignment: .top), count: 4), spacing: Spacing.large) {
        ForEach(phases, id: \.0) { title, phase, note in
            VStack(alignment: .leading, spacing: 0) {
                SidebarSectionLabel(title)
                PhasedList(phase, empty: note, noMatch: noMatch) { rows }
            }
            .frame(maxWidth: .infinity, alignment: .topLeading)
        }
    }
    .padding(Spacing.large)
    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
    .background(Palette.sidebar)
}
