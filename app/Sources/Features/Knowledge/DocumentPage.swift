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
    /// Ask is open beside the file (the shell's side pane).
    @Binding var isAsking: Bool
    /// Starts the file's Ask chat, unless it has one.
    let onAsk: () -> Void
    /// The file Delete is asking about; its own question, as the page sits over Knowledge.
    @State private var deleting: KnowledgeFile?
    /// The path looked up last; until it is, a missing file isn't said to be missing.
    @State private var lookedUp: String?

    public init(
        model: KnowledgeViewModel, path: String, page: Int?, isAsking: Binding<Bool>, onBack: @escaping () -> Void,
        onAsk: @escaping () -> Void
    ) {
        self.model = model
        self.path = path
        self.page = page
        _isAsking = isAsking
        self.onBack = onBack
        self.onAsk = onAsk
    }

    public var body: some View {
        content
            .pageDock(isAsking: $isAsking, isPaneOpen: $isAsking, isReady: model.item(path: path) != nil)
            .onChange(of: isAsking) { _, isAsking in if isAsking { onAsk() } }
            .toolbar {
                if model.item(path: path) != nil {
                    ToolbarItemGroup {
                        IconButton("arrow.up.forward.app", help: KnowledgeCopy.openWithApp) {
                            NSWorkspace.shared.open(model.fileURL(path))
                        }
                        if let file = model.item(path: path), URL(filePath: file.name).canBePictured {
                            IconButton(
                                "photo.on.rectangle",
                                help: file.pictures ? KnowledgeCopy.picturesOn : KnowledgeCopy.picturesOff,
                                tone: file.pictures ? .accent : .neutral
                            ) { Task { await model.setPictures(file, on: !file.pictures) } }
                        }
                        IconButton("folder", help: KnowledgeCopy.showInFinder) {
                            NSWorkspace.shared.activateFileViewerSelecting([model.fileURL(path)])
                        }
                        IconButton("trash", help: SharedCopy.delete, tone: .destructive) {
                            deleting = model.item(path: path)
                        }
                    }
                }
            }
            .task(id: path) {
                await model.find(path: path)
                lookedUp = path
                // Ask open from the file before: this file's chat beside it.
                if isAsking { onAsk() }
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
