#if os(macOS)
    import AppKit
    import Client
    import SwiftUI
    import UI

    /// One Knowledge file on the detail's stack: Markdown written as notes are, any other file in the shared reader.
    public struct DocumentPage: View {
        let model: KnowledgeViewModel
        let path: String
        let onBack: () -> Void
        /// Starts the file's Ask chat, unless it has one.
        let onAsk: () -> Void
        /// The file Delete is asking about; its own question, as the page sits over Knowledge.
        @State private var deleting: KnowledgeFile?
        /// The path looked up last; until it is, a missing file isn't said to be missing.
        @State private var lookedUp: String?

        public init(
            model: KnowledgeViewModel, path: String, onBack: @escaping () -> Void, onAsk: @escaping () -> Void
        ) {
            self.model = model
            self.path = path
            self.onBack = onBack
            self.onAsk = onAsk
        }

        public var body: some View {
            content
                .pageSurface(surface, perform: perform, accessory: markup.map { HighlightButton($0.pdf) })
                .askPane(about: model.item(path: path)?.path, start: onAsk)
                .task(id: path) {
                    await model.find(path: path)
                    lookedUp = path
                }
                .deleteConfirmation(
                    $deleting, title: { _ in KnowledgeCopy.deleteQuestion },
                    message: { _ in KnowledgeCopy.deleteMessage }
                ) { item in
                    Task {
                        await model.delete(item)
                        onBack()
                    }
                }
        }

        /// The PDF shown, once it is open.
        private var markup: DocumentMarkup? { model.markup(path: path) }

        /// The page's chrome: the file's actions, Ask in the dock, its chat in the pane.
        private var surface: PageSurface {
            let file = model.item(path: path)
            return PageSurface(
                actions: file.map(actions) ?? [], more: file.map(more),
                dock: SurfaceDock(hasAsk: true, isReady: file != nil), pane: [.ask])
        }

        /// A PDF's is Markup, once it is open; any other file's opens it in its app.
        private func actions(_ file: KnowledgeFile) -> [SurfaceAction] {
            isPDF(file) ? markup.map { [markUp($0.pdf)] } ?? [] : [openWithApp]
        }

        private func isPDF(_ file: KnowledgeFile) -> Bool { file.mediaType == "application/pdf" }

        private func markUp(_ pdf: PDFMarkup) -> SurfaceAction {
            SurfaceAction(
                Action.markup.rawValue, title: KnowledgeCopy.markup, systemImage: "pencil.tip.crop.circle",
                kind: .toggle(isOn: pdf.isBarShown), isEnabled: pdf.canMarkUp,
                shortcut: KeyboardShortcut("a", modifiers: [.command, .shift]))
        }

        private var openWithApp: SurfaceAction {
            SurfaceAction(
                Action.openWithApp.rawValue, title: KnowledgeCopy.openWithApp, systemImage: "arrow.up.forward.app")
        }

        /// ⋯: the file's other actions; a PDF, whose toolbar holds its marks, is opened in its app from here.
        private func more(_ file: KnowledgeFile) -> SurfaceAction {
            let showInFinder = SurfaceAction(Action.showInFinder.rawValue, title: ShowInFinderAction.title)
            let pictures = SurfaceAction(
                Action.pictures.rawValue, title: SharedCopy.pictures, kind: .toggle(isOn: file.pictures))
            let delete = SurfaceAction(Action.delete.rawValue, title: SharedCopy.deleteEllipsis, role: .destructive)
            let sections = [
                isPDF(file) ? [openWithApp, showInFinder] : [showInFinder],
                URL(filePath: file.name).canBePictured ? [pictures] : [],
                [delete],
            ]
            return SurfaceAction(
                Action.more.rawValue, title: KnowledgeCopy.more, systemImage: "ellipsis",
                kind: .menu(sections.filter { !$0.isEmpty }.map { SurfaceSection(items: $0) }))
        }

        /// The page's actions, by their ids in the surface.
        private enum Action: String {
            case openWithApp, markup, more, pictures, showInFinder, delete
        }

        private func perform(_ event: SurfaceEvent) {
            guard case .action(let id) = event, let action = Action(rawValue: id), let file = model.item(path: path)
            else {
                return
            }
            switch action {
            case .openWithApp:
                // The other app opens the file with every mark made here.
                Task {
                    await markup?.finish()
                    NSWorkspace.shared.open(model.fileURL(path))
                }
            case .markup: markup?.pdf.isBarShown.toggle()
            case .pictures: Task { await model.setPictures(file, on: !file.pictures) }
            case .showInFinder: NSWorkspace.shared.activateFileViewerSelecting([model.fileURL(path)])
            case .delete: deleting = file
            case .more: break
            }
        }

        @ViewBuilder private var content: some View {
            if let item = model.item(path: path) {
                let url = model.fileURL(path)
                if DocumentView.isMarkdown(url: url, mediaType: item.mediaType) {
                    editor
                } else if isPDF(item) {
                    PDFPage(model: model, path: path).id(path)
                } else {
                    DocumentView(url: url, isText: item.isText, place: model.documentPlace(path: path))
                }
            } else if lookedUp != path {
                Color.clear
            } else {
                EmptyState(KnowledgeCopy.title, systemImage: SessionSymbol.document, message: KnowledgeCopy.missing)
            }
        }

        /// A Markdown file, written as meeting notes are: in the page's frame, its outline beside it, saved as it's typed.
        @ViewBuilder private var editor: some View {
            Group {
                if let text = model.text(path: path) {
                    DestinationPage(failure: text.failure) {
                        NotesEditor(
                            document: path, text: text.text, placeholder: KnowledgeCopy.placeholder, onEdit: text.edit
                        )
                        .enginePlace(model.documentPlace(path: path), in: text.text, document: path)
                    }
                    .engineOutline(document: path)
                } else {
                    Color.clear
                }
            }
            .task(id: path) { await model.readText(path: path) }
        }
    }
#endif
