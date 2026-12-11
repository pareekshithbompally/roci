import AppKit
import Client
import SwiftUI
import UI

/// One Knowledge file in the shared reader, full width, pushed on the detail's stack (its Back is the native one). Ask
/// floats at its bottom right and opens the file's chat inline above itself (docs/plans/knowledge-dictations-ui.md).
public struct DocumentPage<Ask: View>: View {
    let model: KnowledgeViewModel
    let path: String
    let page: Int?
    let onBack: () -> Void
    /// Starts the Ask chat the first time Ask is pressed.
    let onAsk: () -> Void
    /// Starts it afresh (the panel's New Chat).
    let onNewAsk: () -> Void
    let ask: Ask
    /// The file Delete is asking about; its own question, as the page sits over Knowledge.
    @State private var deleting: KnowledgeFile?
    @State private var asking = false
    /// The path looked up last; until it is, a missing file isn't said to be missing.
    @State private var lookedUp: String?

    public init(
        model: KnowledgeViewModel, path: String, page: Int?, onBack: @escaping () -> Void,
        onAsk: @escaping () -> Void, onNewAsk: @escaping () -> Void, @ViewBuilder ask: () -> Ask
    ) {
        self.model = model
        self.path = path
        self.page = page
        self.onBack = onBack
        self.onAsk = onAsk
        self.onNewAsk = onNewAsk
        self.ask = ask()
    }

    public var body: some View {
        content
            .floatingPanel(
                KnowledgeCopy.ask, glyph: .mark, isPresented: $asking,
                barTitle: model.item(path: path)?.name ?? KnowledgeCopy.title,
                barAction: PanelBarAction("plus", help: SharedCopy.newChat, action: onNewAsk),
                closeLabel: KnowledgeCopy.closeAsk
            ) { ask }
            .onChange(of: asking) { _, open in if open { onAsk() } }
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
            DocumentView(url: model.fileURL(path), mediaType: item.mediaType, isText: item.isText, page: page)
        } else if lookedUp != path {
            Color.clear
        } else {
            EmptyState(KnowledgeCopy.title, systemImage: SessionSymbol.document, message: KnowledgeCopy.missing)
        }
    }
}
