import AppKit
import Client
import SwiftUI
import UI

/// Dictations in the destination frame (docs/design-system.md §7): days of rows, one open in place with its words, its
/// facts, Copy and Delete. The toolbar holds the search; ↑↓ move, Return opens or closes, ⌘C copies, Delete asks first.
public struct DictationsView: View {
    @Bindable var model: DictationsViewModel

    public init(model: DictationsViewModel) {
        self.model = model
    }

    public var body: some View {
        content
            .searchable(text: $model.query, placement: .toolbar, prompt: DictationsCopy.search)
            .task { await model.load() }
            .confirmationDialog(
                DictationsCopy.deleteQuestion,
                isPresented: Binding(get: { model.deleting != nil }, set: { if !$0 { model.deleting = nil } }),
                presenting: model.deleting
            ) { _ in
                Button(DictationsCopy.delete, role: .destructive) { Task { await model.confirmDelete() } }
            } message: { _ in
                Text(DictationsCopy.deleteMessage)
            }
    }

    @ViewBuilder private var content: some View {
        DestinationPage(failure: model.failure, paging: paging) {
            PhasedList(
                model.phase,
                empty: ListNote(
                    DictationsCopy.title, systemImage: SessionSymbol.dictation, message: DictationsCopy.empty),
                noMatch: ListNote(DictationsCopy.noMatch)
            ) {
                ForEach(model.days) { day in
                    PageGroup(day.title) {
                        ForEach(day.items) { row($0) }
                    }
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
            model.toggleSelected(); return .handled
        }
        .onKeyPress(.delete) {
            guard let selected = model.selected else { return .ignored }
            model.deleting = selected
            return .handled
        }
        .onCopyCommand { model.selected?.dictation.map { [NSItemProvider(object: $0.text as NSString)] } ?? [] }
    }

    /// Dictations page in as the list scrolls.
    private var paging: Paging {
        model.phase.paging(hasMore: model.hasMore) { Task { await model.loadMore() } }
    }

    /// A dictation's row; a hit shows its excerpt with the matched words strong, and its whole words once open when
    /// the dictation has been listed.
    private func row(_ entry: DictationsViewModel.Entry) -> some View {
        let isOpen = model.openId == entry.id
        let whole = isOpen ? entry.dictation : nil
        return PageRow(
            whole?.text ?? entry.text, ranges: whole == nil ? entry.ranges : [],
            isSelected: model.selectedId == entry.id, isExpanded: isOpen
        ) {
            Text(entry.at.formatted(date: .omitted, time: .shortened))
        } expanded: {
            HStack(spacing: Spacing.small) {
                Text(DictationsCopy.facts(entry))
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                if let credit = entry.dictation?.model { ModelBadge(credit) }
                Spacer(minLength: .zero)
                if let dictation = entry.dictation { CopyButton(dictation.text, help: DictationsCopy.copy) }
                IconButton("trash", help: DictationsCopy.delete) { model.deleting = entry }
            }
        }
        .onTapGesture { model.toggle(entry.id) }
        .contextMenu {
            if let dictation = entry.dictation {
                Button(DictationsCopy.copy) { Clipboard.copy(dictation.text) }
            }
            Button(DictationsCopy.delete, role: .destructive) { model.deleting = entry }
        }
        .accessibilityAddTraits(.isButton)
    }
}

#Preview("Dictations", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let client = MockClient()
    Page(title: "Dictations") {
        DictationsView(model: DictationsViewModel(client: client))
    }
}
