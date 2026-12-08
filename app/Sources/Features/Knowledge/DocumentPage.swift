import AppKit
import Client
import SwiftUI
import UI

/// One Knowledge file in the shared reader; Ask (`ask`) is the inspector's chat about it (docs/plans/knowledge.md).
public struct DocumentPage<Ask: View>: View {
    let model: KnowledgeViewModel
    let path: String
    let page: Int?
    let onBack: () -> Void
    /// Starts the Ask chat the first time Ask is pressed.
    let onAsk: () -> Void
    let ask: Ask
    @State private var confirmingDelete = false
    @State private var asking = false
    /// The path looked up last; until it is, a missing file isn't said to be missing.
    @State private var lookedUp: String?

    public init(
        model: KnowledgeViewModel, path: String, page: Int?, onBack: @escaping () -> Void,
        onAsk: @escaping () -> Void, @ViewBuilder ask: () -> Ask
    ) {
        self.model = model
        self.path = path
        self.page = page
        self.onBack = onBack
        self.onAsk = onAsk
        self.ask = ask()
    }

    public var body: some View {
        content
            .inspector(isPresented: $asking) {
                ask.inspectorColumnWidth(
                    min: Layout.inspectorMin, ideal: Layout.inspectorIdeal, max: Layout.inspectorMax)
            }
            .toolbar {
                ToolbarItem(placement: .navigation) {
                    IconButton("chevron.left", help: KnowledgeCopy.back, action: onBack)
                }
                if model.item(path: path) != nil {
                    ToolbarItemGroup {
                        IconButton("bubble.left.and.text.bubble.right", help: KnowledgeCopy.ask) {
                            if !asking { onAsk() }
                            asking.toggle()
                        }
                        IconButton("arrow.up.forward.app", help: KnowledgeCopy.openWithApp) {
                            NSWorkspace.shared.open(model.fileURL(path))
                        }
                        IconButton("folder", help: KnowledgeCopy.showInFinder) {
                            NSWorkspace.shared.activateFileViewerSelecting([model.fileURL(path)])
                        }
                        IconButton("trash", help: KnowledgeCopy.delete, tone: .destructive) {
                            confirmingDelete = true
                        }
                    }
                }
            }
            .task(id: path) {
                await model.find(path: path)
                lookedUp = path
            }
            .confirmationDialog(KnowledgeCopy.deleteQuestion, isPresented: $confirmingDelete) {
                Button(KnowledgeCopy.delete, role: .destructive) {
                    model.deleting = model.item(path: path)
                    Task {
                        await model.confirmDelete()
                        onBack()
                    }
                }
            } message: {
                Text(KnowledgeCopy.deleteMessage)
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
