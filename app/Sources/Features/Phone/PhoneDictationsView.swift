#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Dictations on the iPhone: each one in two lines, a tap for all of its words, a swipe to copy or delete.
    struct PhoneDictationsView: View {
        @Bindable var model: DictationsViewModel
        /// One can be deleted now.
        let canChange: Bool
        /// The one shown whole.
        @State private var opened: DictationsViewModel.Entry?

        var body: some View {
            Page(title: DictationsCopy.title) { list }
                .searchable(text: $model.query, prompt: DictationsCopy.search)
                .task { await model.load() }
                .sheet(item: $opened) { entry in
                    BottomSheet(SharedCopy.when(entry.at)) { WholeText(words(of: entry)) }
                }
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

        private func words(of entry: DictationsViewModel.Entry) -> String { entry.dictation?.text ?? entry.text }

        private func row(_ entry: DictationsViewModel.Entry) -> some View {
            let words = words(of: entry)
            return Button {
                opened = entry
            } label: {
                DatedRow(words, when: SharedCopy.when(entry.at))
            }
            .swipeActions {
                SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete) { model.deleting = entry }
                    .disabled(!canChange)
                SwipeButton(DictationsCopy.copy, systemImage: CopyButton.symbol) { Clipboard.copy(words) }
            }
            .contextMenu {
                CopyButton(words, title: DictationsCopy.copy)
                DeleteAction { model.deleting = entry }.disabled(!canChange)
            }
        }
    }
#endif
