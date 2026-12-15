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
            .pageSurface(surface, query: $model.query, perform: perform)
            .fileImporter(isPresented: $isAdding, allowedContentTypes: [.item], allowsMultipleSelection: true) {
                if case .success(let urls) = $0 { Task { await model.add(urls) } }
            }
            .dropDestination(for: URL.self) { urls, _ in
                Task { await model.add(urls) }
                return true
            }
            .task { await model.load() }
            .sheet(item: $model.pendingAdd) { pending in
                AddFilesSheet(pending, onCancel: { model.pendingAdd = nil }) { _, pictures in
                    Task { await model.confirmAdd(pictures: pictures) }
                }
            }
            .deleteConfirmation(
                $model.deleting, title: { _ in KnowledgeCopy.deleteQuestion },
                message: { _ in KnowledgeCopy.deleteMessage }
            ) { item in Task { await model.delete(item) } }
    }

    /// The page's chrome (docs/plans/page-surface.md): the count, Show, search and Add in the dock.
    private var surface: PageSurface {
        PageSurface(
            subtitle: KnowledgeCopy.count(model.count, more: model.countIsPartial), actions: [.filters([show])],
            search: .field(prompt: KnowledgeCopy.search),
            dock: SurfaceDock(actions: [
                SurfaceAction(Action.add.rawValue, title: KnowledgeCopy.add, systemImage: "plus")
            ]))
    }

    private var show: SurfaceFilter {
        SurfaceFilter(
            "show", title: KnowledgeCopy.scopeLabel,
            options: KnowledgeShow.allCases.map { .init($0.surfaceID, title: KnowledgeCopy.show($0)) },
            selected: model.show.surfaceID)
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case add
    }

    private func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event else { return }
        if Action(rawValue: id) == .add {
            isAdding = true
        } else if let picked = show.option(picked: id).flatMap(KnowledgeShow.init(surfaceID:)) {
            model.show = picked
        }
    }

    @ViewBuilder private var content: some View {
        ListPage(
            columns: Self.columns, phase: model.phase,
            empty: ListNote(KnowledgeCopy.title, systemImage: "books.vertical", message: KnowledgeCopy.empty),
            noMatch: ListNote(KnowledgeCopy.noMatch, systemImage: "magnifyingglass"), failure: model.failure,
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

    /// Name, then kind, pages, added and state.
    private static let columns = ListColumns(
        name: KnowledgeCopy.nameColumn, hasGlyph: true,
        columns: [
            .init(KnowledgeCopy.kindColumn, width: Layout.listColumnWide),
            .init(KnowledgeCopy.pagesColumn, width: Layout.listColumnNarrow, alignment: .trailing),
            .init(KnowledgeCopy.addedColumn, width: Layout.listColumnWide),
            .init(KnowledgeCopy.stateColumn, width: Layout.listColumnRegular),
        ])

    private func row(_ item: KnowledgeFile) -> some View {
        ColumnRow(
            item.name, ranges: model.nameRanges(item), columns: Self.columns, isSelected: model.selectedId == item.id
        ) {
            FileTypeIcon(name: item.name)
        } cells: {
            Text(KnowledgeCopy.kind(item))
            Text(KnowledgeCopy.pages(item))
            Text(KnowledgeCopy.added(item))
            // Every file says where it stands in the index, as the old app's state marks did.
            switch item.state {
            case .pending:
                StatusBadge(
                    item.picturesTotal > 0
                        ? KnowledgeCopy.indexingPictures(item)
                        : SharedCopy.indexing(model.indexing.fraction(of: item.id)),
                    tone: .active, systemImage: "circle.dotted")
            case .ready: StatusBadge(KnowledgeCopy.ready, tone: .success, systemImage: "checkmark")
            case .failed:
                StatusBadge(SharedCopy.unreadable, tone: .failure, systemImage: "exclamationmark.triangle")
                    .help(item.error ?? "")
            case nil: StatusBadge(KnowledgeCopy.notSearched, systemImage: "minus")
            }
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
            Button(SharedCopy.deleteEllipsis, role: .destructive) { model.deleting = item }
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
