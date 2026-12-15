import AppKit
import Client
import SwiftUI
import UI

/// Dictations on the list page (docs/plans/knowledge-dictations-ui.md): days of rows with their length, model and time,
/// one open in place with its words, Copy and Delete. The toolbar holds the search; ↑↓ move, Return opens or closes, ⌘C
/// copies, Delete asks first.
public struct DictationsView: View {
    @Bindable var model: DictationsViewModel

    public init(model: DictationsViewModel) {
        self.model = model
    }

    public var body: some View {
        content
            .pageSurface(
                PageSurface(
                    subtitle: DictationsCopy.count(model.entries.count, more: model.hasMore),
                    search: .field(prompt: DictationsCopy.search)),
                query: $model.query
            ) { _ in }
            .task { await model.load() }
            .deleteConfirmation(
                $model.deleting, title: { _ in DictationsCopy.deleteQuestion },
                message: { _ in DictationsCopy.deleteMessage }
            ) { entry in Task { await model.delete(entry) } }
    }

    @ViewBuilder private var content: some View {
        ListPage(
            columns: Self.columns,
            phase: model.phase,
            empty: ListNote(DictationsCopy.title, systemImage: SessionSymbol.dictation, message: DictationsCopy.empty),
            noMatch: ListNote(DictationsCopy.noMatch, systemImage: "magnifyingglass"), failure: model.failure,
            paging: model.paging, place: model.place
        ) {
            ForEach(model.days) { day in
                PageGroup(day.title) {
                    ForEach(day.items) { row($0) }
                }
            }
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.upArrow) {
            model.move(-1); return .handled
        }
        .onKeyPress(.downArrow) {
            model.move(1); return .handled
        }
        .onKeyPress(.return) {
            model.toggleSelectedDetails(); return .handled
        }
        .onKeyPress(.delete) {
            guard let selected = model.selected else { return .ignored }
            model.deleting = selected
            return .handled
        }
        .onCopyCommand { model.selected?.dictation.map { [NSItemProvider(object: $0.text as NSString)] } ?? [] }
    }

    /// Words, then length, model and time.
    private static let columns = ListColumns(
        name: DictationsCopy.wordsColumn,
        columns: [
            .init(DictationsCopy.lengthColumn, width: Layout.listColumnNarrow, alignment: .trailing),
            .init(DictationsCopy.modelColumn, width: Layout.listColumnBadge),
            .init(DictationsCopy.timeColumn, width: Layout.listColumnRegular, alignment: .trailing),
        ])

    /// A dictation's details, as its ⓘ shows them: its words in full, its facts and actions.
    private func details(_ entry: DictationsViewModel.Entry) -> RowDetails {
        RowDetails(
            isPresented: model.selection.details(of: entry.id, close: model.closeDetails),
            toggle: { model.toggleDetails(entry.id) }
        ) {
            DetailsPopover(text: entry.dictation?.text ?? entry.text, facts: DictationsCopy.facts(entry)) {
                actions(entry)
            }
        }
    }

    /// A dictation's actions, the same in its context menu and its details popover: Copy, then Delete (it asks first).
    @ViewBuilder private func actions(_ entry: DictationsViewModel.Entry) -> some View {
        if let dictation = entry.dictation { CopyButton(dictation.text, title: DictationsCopy.copy) }
        Button(SharedCopy.deleteEllipsis, role: .destructive) {
            model.closeDetails()
            model.deleting = entry
        }
    }

    /// A dictation's row (a hit shows its excerpt, matched words strong); ⓘ, Return or a double-click shows its details.
    private func row(_ entry: DictationsViewModel.Entry) -> some View {
        ColumnRow(
            entry.text, ranges: entry.ranges, columns: Self.columns,
            isSelected: model.selection.selectedId == entry.id, details: details(entry)
        ) {
            Text(DictationsCopy.length(entry))
            if let credit = entry.dictation?.model { ModelBadge(credit) } else { Text(verbatim: "") }
            Text(entry.at.formatted(date: .omitted, time: .shortened))
        }
        .onTapGesture(count: 2) { model.toggleDetails(entry.id) }
        .onTapGesture { model.select(entry.id) }
        .contextMenu { actions(entry) }
        .accessibilityAddTraits(.isButton)
    }
}

#Preview("Dictations", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let client = MockClient()
    Page(title: "Dictations") {
        DictationsView(model: DictationsViewModel(client: client))
    }
}
