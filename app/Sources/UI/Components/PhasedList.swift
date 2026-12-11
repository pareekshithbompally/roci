import SwiftUI

/// A paged list's rows by `ListPhase`: the skeleton on first load and under the rows while more load.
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

    // A group, not a stack: the rows stay the parent's own (a lazy stack keeps them lazy); one crossfade per stage.
    public var body: some View {
        Group {
            switch phase.stage {
            case .loading: Skeleton()
            case .empty: empty
            case .noMatch: noMatch
            case .content:
                if case .failed(let message) = phase { FailureNote(message) }
                rows
                if phase == .loadingMore { Skeleton(count: Layout.skeletonMoreLines) }
            }
        }
        .transition(.opacity)
        .motion(Motion.standard, value: phase.stage)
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
