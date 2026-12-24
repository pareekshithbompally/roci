import SwiftUI

/// A paged list's rows by `ListPhase`: placeholders on a first load (docs/UI.md §6) and under the rows for more.
public struct PhasedList<Rows: View>: View {
    private let phase: ListPhase
    private let empty: ListNote
    private let noMatch: ListNote
    private let retry: (() -> Void)?
    private let rows: Rows

    /// `retry`: reads a failed list again, as the failure's Try Again.
    public init(
        _ phase: ListPhase, empty: ListNote, noMatch: ListNote, retry: (() -> Void)? = nil,
        @ViewBuilder rows: () -> Rows
    ) {
        self.phase = phase
        self.empty = empty
        self.noMatch = noMatch
        self.retry = retry
        self.rows = rows()
    }

    public var body: some View {
        LoadingGate(isLoading: phase.stage == .loading) { show in
            if show == .placeholder { PlaceholderRows() } else { loaded }
        }
        // The rows and the empty or no-match note crossfade, once per change between them.
        .motion(Motion.standard, value: phase.note)
    }

    @ViewBuilder private var loaded: some View {
        switch phase.stage {
        case .empty: empty
        case .noMatch: noMatch
        default:
            if case .failed(let message) = phase {
                FailureNote(message, action: retry.map { (String(localized: "Try Again"), $0) })
            }
            rows
            if phase == .loadingMore { PlaceholderRows(count: Layout.placeholderMoreRows) }
        }
    }
}

#Preview("Phased list", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewTall)) {
    let rows = ForEach(["Weekly standup", "Launch checklist"], id: \.self) { Row($0, systemImage: "bubble.left") }
    let empty = ListNote("No dictations yet", systemImage: "mic", message: "Hold the shortcut and speak.")
    let noMatch = ListNote("No results", systemImage: "magnifyingglass", message: "Try other words.")
    let quiet = ListNote("No recordings or chats yet")
    let phases: [(String, ListPhase, ListNote)] = [
        ("First load", .firstLoad, empty), ("Loaded", .loaded, empty), ("Refreshing", .refreshing, empty),
        ("Loading more", .loadingMore, empty),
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
