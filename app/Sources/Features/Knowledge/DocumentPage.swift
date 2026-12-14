import AppKit
import Client
import SwiftUI
import UI

/// One Knowledge file on the detail's stack: Markdown written as notes are, any other file in the shared reader.
public struct DocumentPage: View {
    let model: KnowledgeViewModel
    let path: String
    let page: Int?
    let onBack: () -> Void
    /// Starts the file's Ask chat, unless it has one.
    let onAsk: () -> Void
    @Environment(\.sidePane) private var sidePane
    /// The file Delete is asking about; its own question, as the page sits over Knowledge.
    @State private var deleting: KnowledgeFile?
    /// The path looked up last; until it is, a missing file isn't said to be missing.
    @State private var lookedUp: String?

    public init(
        model: KnowledgeViewModel, path: String, page: Int?, onBack: @escaping () -> Void, onAsk: @escaping () -> Void
    ) {
        self.model = model
        self.path = path
        self.page = page
        self.onBack = onBack
        self.onAsk = onAsk
    }

    public var body: some View {
        content
            .pageSurface(surface, perform: perform)
            .onChange(of: sidePane?.shown == .ask) { _, isAsking in if isAsking { onAsk() } }
            .task(id: path) {
                await model.find(path: path)
                lookedUp = path
                // Ask open from the file before: this file's chat beside it.
                if sidePane?.shown == .ask { onAsk() }
            }
            .deleteConfirmation(
                $deleting, title: { _ in KnowledgeCopy.deleteQuestion }, message: { _ in KnowledgeCopy.deleteMessage }
            ) { item in
                Task {
                    await model.delete(item)
                    onBack()
                }
            }
    }

    /// The page's chrome (docs/plans/page-surface.md): the file's actions, Ask in the dock, its chat in the pane.
    private var surface: PageSurface {
        let file = model.item(path: path)
        var actions: [SurfaceAction] = []
        if let file {
            actions.append(
                SurfaceAction(
                    Action.openWithApp.rawValue, title: KnowledgeCopy.openWithApp, systemImage: "arrow.up.forward.app"))
            if URL(filePath: file.name).canBePictured {
                actions.append(
                    SurfaceAction(
                        Action.pictures.rawValue,
                        title: file.pictures ? KnowledgeCopy.picturesOn : KnowledgeCopy.picturesOff,
                        systemImage: "photo.on.rectangle", tone: file.pictures ? .accent : .neutral))
            }
            actions.append(
                SurfaceAction(Action.showInFinder.rawValue, title: KnowledgeCopy.showInFinder, systemImage: "folder"))
            actions.append(
                SurfaceAction(
                    Action.delete.rawValue, title: SharedCopy.delete, systemImage: "trash", tone: .destructive))
        }
        return PageSurface(actions: actions, dock: SurfaceDock(hasAsk: true, isReady: file != nil), pane: [.ask])
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case openWithApp, pictures, showInFinder, delete
    }

    private func perform(_ event: SurfaceEvent) {
        guard case .action(let id) = event, let action = Action(rawValue: id), let file = model.item(path: path) else {
            return
        }
        switch action {
        case .openWithApp: NSWorkspace.shared.open(model.fileURL(path))
        case .pictures: Task { await model.setPictures(file, on: !file.pictures) }
        case .showInFinder: NSWorkspace.shared.activateFileViewerSelecting([model.fileURL(path)])
        case .delete: deleting = file
        }
    }

    @ViewBuilder private var content: some View {
        if let item = model.item(path: path) {
            let url = model.fileURL(path)
            if DocumentView.isMarkdown(url: url, mediaType: item.mediaType) {
                editor
            } else {
                DocumentView(url: url, mediaType: item.mediaType, isText: item.isText, page: page)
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
                        document: path, text: text.text, placeholder: KnowledgeCopy.placeholder, onEdit: text.edit)
                }
                .engineOutline(document: path)
            } else {
                Color.clear
            }
        }
        .task(id: path) { await model.readText(path: path) }
    }
}
