#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// A PDF on its Knowledge page: the reader, the markup bar over it, and why it can't be marked up or saved.
    struct PDFPage: View {
        let model: KnowledgeViewModel
        let path: String
        @Environment(\.scenePhase) private var scenePhase
        @Environment(\.widthClass) private var widthClass

        var body: some View {
            Group {
                if let markup = model.markup(path: path) {
                    PDFMarkupView(markup.pdf, place: model.documentPlace(path: path))
                        .safeAreaInset(edge: .top, spacing: .zero) { header(markup) }
                        .motion(Motion.quick, value: markup.pdf.isBarShown)
                        .onChange(of: scenePhase) { _, phase in
                            if phase != .active { Task { await markup.save() } }
                        }
                } else {
                    Color.clear
                }
            }
            .task { await model.openMarkup(path: path) }
            .onDisappear { Task { await model.leaveMarkup(path: path) } }
        }

        private func header(_ markup: DocumentMarkup) -> some View {
            VStack(spacing: .zero) {
                if markup.pdf.isBarShown { MarkupBar(markup.pdf).transition(.opacity) }
                Group {
                    if !markup.pdf.canMarkUp {
                        Notice(KnowledgeCopy.locked, message: KnowledgeCopy.lockedMessage, systemImage: "lock")
                    }
                    if let failure = markup.failure {
                        FailureNote(failure, action: (KnowledgeCopy.tryAgain, { Task { await markup.save() } }))
                    }
                }
                .padding(.horizontal, widthClass.gutter)
                .padding(.vertical, Spacing.small)
            }
        }
    }

    #Preview("PDF page", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
        PDFPage(model: KnowledgeViewModel(client: MockClient.demo()), path: "assets/files/pricing.pdf")
    }
#endif
