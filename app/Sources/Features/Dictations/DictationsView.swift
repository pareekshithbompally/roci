import AppKit
import Client
import SwiftUI
import UI

/// Dictations on the list page: dated rows, each showing its words, Copy and Delete in its details.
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
        .listKeys(
            model.selected, move: model.move, open: { _ in model.toggleSelectedDetails() },
            delete: { model.deleting = $0 }
        )
        .onCopyCommand { model.selected?.dictation.map { [NSItemProvider(object: $0.text as NSString)] } ?? [] }
    }

    /// A dictation's details, as a click or its ⓘ shows them: its words in full, its facts and actions.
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
        DeleteAction {
            model.closeDetails(entry.id)
            model.deleting = entry
        }
    }

    /// A dictation's row (a hit shows its excerpt, matched words strong); a click, ⓘ or Return shows its details.
    private func row(_ entry: DictationsViewModel.Entry) -> some View {
        ItemRow(
            entry.text, ranges: entry.ranges, context: entry.dictation?.model?.label,
            fact: .text(DictationsCopy.length(entry)), when: SharedCopy.when(entry.at),
            isSelected: model.selection.selectedId == entry.id, details: details(entry)
        ) {
            RowSymbol(SessionSymbol.dictation)
        }
        .onTapGesture { model.toggleDetails(entry.id) }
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
