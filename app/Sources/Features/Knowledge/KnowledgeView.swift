import AppKit
import Client
import SwiftUI
import UI

/// Knowledge's files under their days; ↑↓ move, Return opens, ⌘C copies, Delete asks first (docs/plans/knowledge.md).
public struct KnowledgeView: View {
    @Bindable var model: KnowledgeViewModel
    @Environment(\.openDestination) private var openDestination
    @State private var isAdding = false

    public init(model: KnowledgeViewModel) {
        self.model = model
    }

    public var body: some View {
        content
            .searchable(text: $model.query, placement: .toolbar, prompt: KnowledgeCopy.search)
            .toolbar {
                ToolbarItem {
                    SegmentedChoice(
                        KnowledgeCopy.scopeLabel, selection: $model.scope,
                        options: KnowledgeViewModel.Scope.allCases.map { ($0, KnowledgeCopy.scope($0)) })
                }
                ToolbarItem { IconButton("plus", help: KnowledgeCopy.add) { isAdding = true } }
            }
            .fileImporter(isPresented: $isAdding, allowedContentTypes: [.item], allowsMultipleSelection: true) {
                if case .success(let urls) = $0 { Task { await model.add(urls) } }
            }
            .dropDestination(for: URL.self) { urls, _ in
                Task { await model.add(urls) }
                return true
            }
            .task { await model.load() }
            .confirmationDialog(
                KnowledgeCopy.deleteQuestion,
                isPresented: Binding(get: { model.deleting != nil }, set: { if !$0 { model.deleting = nil } }),
                presenting: model.deleting
            ) { _ in
                Button(KnowledgeCopy.delete, role: .destructive) { Task { await model.confirmDelete() } }
            } message: { _ in
                Text(KnowledgeCopy.deleteMessage)
            }
    }

    @ViewBuilder private var content: some View {
        if !model.isLoading && !model.hasAny {
            EmptyState(KnowledgeCopy.title, systemImage: "books.vertical", message: KnowledgeCopy.empty)
        } else {
            DestinationPage(failure: model.failure, isLoading: model.isLoading) {
                if model.days.isEmpty { ListNote(KnowledgeCopy.noMatch) }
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
                guard let selected = model.selected else { return .ignored }
                open(selected)
                return .handled
            }
            .onKeyPress(.delete) {
                guard let selected = model.selected else { return .ignored }
                model.deleting = selected
                return .handled
            }
            .onCopyCommand { model.selected.map { [NSItemProvider(object: model.fileURL($0.path) as NSURL)] } ?? [] }
        }
    }

    private func row(_ item: KnowledgeFile) -> some View {
        let glyph = Glyph.symbol(SessionSymbol.of(mediaType: item.mediaType, isNote: item.isNote))
        // A file the index doesn't read (a sound, a spreadsheet) has no state, so no badge.
        let isSelected = model.selectedId == item.id
        return PageRow(item.name, glyph: glyph, detail: KnowledgeCopy.facts(item), isSelected: isSelected) {
            switch item.state {
            case .pending: StatusBadge(KnowledgeCopy.indexing, tone: .active)
            case .failed: StatusBadge(KnowledgeCopy.unreadable, tone: .failure).help(item.error ?? "")
            case .ready, nil: EmptyView()
            }
        } expanded: {
            EmptyView()
        }
        .onTapGesture {
            model.select(item.id)
            open(item)
        }
        .contextMenu {
            Button(KnowledgeCopy.open) { open(item) }
            Button(KnowledgeCopy.showInFinder) {
                NSWorkspace.shared.activateFileViewerSelecting([model.fileURL(item.path)])
            }
            Button(KnowledgeCopy.delete, role: .destructive) { model.deleting = item }
        }
        .accessibilityAddTraits(.isButton)
    }

    private func open(_ item: KnowledgeFile) {
        openDestination(.document(path: item.path, page: nil))
    }
}

#Preview("Knowledge", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Knowledge") {
        KnowledgeView(model: KnowledgeViewModel(client: MockClient()))
    }
}
