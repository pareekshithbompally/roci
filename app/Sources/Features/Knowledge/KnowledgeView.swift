#if os(macOS)
    import AppKit
    import Client
    import SwiftUI
    import UI

    /// Knowledge's files under their dates; ↑↓ move, Return opens, ⌘C copies, Delete asks first.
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

        /// The page's chrome: the count, Show, Add and search.
        private var surface: PageSurface {
            PageSurface(
                subtitle: KnowledgeCopy.count(model.count, more: model.countIsPartial), filters: [show],
                create: SurfaceAction(Action.add.rawValue, title: KnowledgeCopy.add, systemImage: "plus"),
                search: .field(prompt: KnowledgeCopy.search))
        }

        private var show: SurfaceFilter {
            SurfaceFilter(
                "show", title: KnowledgeCopy.scopeLabel,
                options: KnowledgeShow.allCases.map { .init($0.surfaceID, title: KnowledgeCopy.show($0)) },
                selected: model.show.surfaceID, standard: KnowledgeShow.all.surfaceID)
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
                phase: model.phase,
                empty: ListNote(
                    KnowledgeCopy.title, systemImage: SessionSymbol.knowledge, message: KnowledgeCopy.empty),
                noMatch: ListNote(KnowledgeCopy.noMatch, systemImage: "magnifyingglass"), failure: model.failure,
                paging: model.paging, place: model.place
            ) {
                ForEach(model.days) { day in
                    PageGroup(day.title) {
                        ForEach(day.items) { row($0) }
                    }
                }
            }
            .listKeys(model.selected, move: model.move, open: open, delete: { model.deleting = $0 })
            .onCopy { model.selected.map { [NSItemProvider(object: model.fileURL($0.path) as NSURL)] } ?? [] }
        }

        private func row(_ item: KnowledgeFile) -> some View {
            ItemRow(
                item.name, ranges: model.nameRanges(item), context: KnowledgeCopy.facts(item), fact: state(item),
                when: SharedCopy.when(item.addedAt),
                isSelected: model.selection.selectedId == item.id
            ) {
                FileTypeIcon(name: item.name)
            }
            .help(item.error ?? "")
            .onTapGesture {
                model.select(item.id)
                open(item)
            }
            .contextMenu {
                ItemAction(SharedCopy.open, systemImage: "arrow.up.forward") { open(item) }
                ShowInFinderAction(url: model.fileURL(item.path))
                DeleteAction { model.deleting = item }
            }
            .accessibilityAddTraits(.isButton)
        }

        /// Where it stands in the index, unless it is ready.
        private func state(_ item: KnowledgeFile) -> RowFact? {
            switch item.state {
            case .pending:
                let words =
                    item.picturesTotal > 0
                    ? KnowledgeCopy.indexingPictures(item) : SharedCopy.indexing(model.indexing.fraction(of: item.id))
                return .state(words, tone: .active, systemImage: "circle.dotted")
            case .ready: return nil
            case .failed: return .state(SharedCopy.unreadable, tone: .failure, systemImage: "exclamationmark.triangle")
            case nil: return .state(KnowledgeCopy.notSearched, tone: .neutral, systemImage: "minus")
            }
        }

        private func open(_ item: KnowledgeFile) {
            openDestination(.document(path: item.path))
        }
    }

    #Preview("Knowledge", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
        Page(title: "Knowledge") {
            KnowledgeView(model: KnowledgeViewModel(client: MockClient()))
        }
    }
#endif
