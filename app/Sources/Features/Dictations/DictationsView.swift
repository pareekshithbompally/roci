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
        if !model.isLoading && !model.hasAny {
            EmptyState(DictationsCopy.title, systemImage: "mic", message: DictationsCopy.empty)
        } else {
            DestinationPage(failure: model.failure, isLoading: model.isLoading) {
                if model.days.isEmpty {
                    Text(DictationsCopy.noMatch)
                        .font(Typography.body)
                        .foregroundStyle(Palette.secondaryText)
                }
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
                model.toggleSelected(); return .handled
            }
            .onKeyPress(.delete) {
                guard let selected = model.selected else { return .ignored }
                model.deleting = selected
                return .handled
            }
            .onCopyCommand { model.selected.map { [NSItemProvider(object: $0.text as NSString)] } ?? [] }
        }
    }

    private func row(_ dictation: Dictation) -> some View {
        let isOpen = model.openId == dictation.id
        return PageRow(dictation.text, isSelected: model.selectedId == dictation.id, isExpanded: isOpen) {
            Text(dictation.createdAt.formatted(date: .omitted, time: .shortened))
        } expanded: {
            HStack(spacing: Spacing.small) {
                Text(DictationsCopy.facts(dictation))
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                Spacer(minLength: .zero)
                CopyButton(dictation.text, help: DictationsCopy.copy)
                IconButton("trash", help: DictationsCopy.delete) { model.deleting = dictation }
            }
        }
        .onTapGesture { model.toggle(dictation.id) }
        .contextMenu {
            Button(DictationsCopy.copy) { Clipboard.copy(dictation.text) }
            Button(DictationsCopy.delete, role: .destructive) { model.deleting = dictation }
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
