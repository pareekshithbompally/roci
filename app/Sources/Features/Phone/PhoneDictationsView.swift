#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Dictations on the iPhone: each one's words, a tap for all of them, a swipe to copy or delete.
    struct PhoneDictationsView: View {
        @Bindable var model: DictationsViewModel
        /// The ones shown whole.
        @State private var opened: Set<String> = []
        private static let closedLines = 3

        var body: some View {
            Page(title: DictationsCopy.title) { list }
                .searchable(text: $model.query, prompt: DictationsCopy.search)
                .task { await model.load() }
                .deleteConfirmation(
                    $model.deleting, title: { _ in DictationsCopy.deleteQuestion },
                    message: { _ in PhoneCopy.deleteMessage }
                ) { entry in Task { await model.delete(entry) } }
        }

        private var list: some View {
            List {
                if let failure = model.failure { FailureNote(failure) }
                ForEach(model.days) { day in
                    Section(day.title) { ForEach(day.items) { row($0) } }
                }
                if model.paging.hasMore {
                    ProgressView().frame(maxWidth: .infinity).onAppear { model.paging.loadMore() }
                }
            }
            .glyphRefresh { await model.reload() }
            .overlay { note }
        }

        @ViewBuilder private var note: some View {
            switch model.phase {
            case .firstLoad: ProgressView()
            case .empty:
                EmptyState(DictationsCopy.title, systemImage: SessionSymbol.dictation, message: DictationsCopy.empty)
            case .noMatch: EmptyState(DictationsCopy.noMatch, systemImage: "magnifyingglass")
            default: EmptyView()
            }
        }

        private func row(_ entry: DictationsViewModel.Entry) -> some View {
            let words = entry.dictation?.text ?? entry.text
            return Button {
                opened.formSymmetricDifference([entry.id])
            } label: {
                VStack(alignment: .leading, spacing: Spacing.xSmall) {
                    Text(words)
                        .font(Typography.body).foregroundStyle(Palette.primaryText)
                        .lineLimit(opened.contains(entry.id) ? nil : Self.closedLines)
                    Text(SharedCopy.when(entry.at)).font(Typography.callout).foregroundStyle(Palette.secondaryText)
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .swipeActions {
                Button(SharedCopy.delete, systemImage: "trash", role: .destructive) { model.deleting = entry }
                Button(DictationsCopy.copy, systemImage: "doc.on.doc") { Clipboard.copy(words) }
            }
            .contextMenu {
                CopyButton(words, title: DictationsCopy.copy)
                DeleteAction { model.deleting = entry }
            }
        }
    }
#endif
