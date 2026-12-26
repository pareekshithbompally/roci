#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Dictations on the iPhone, those the Mac hasn't got yet first: a tap for all of the words, a swipe to copy or delete.
    struct PhoneDictationsView: View {
        @Bindable var model: DictationsViewModel
        let speech: PhoneSpeechViewModel
        /// One can be deleted now.
        let canChange: Bool
        /// The one shown whole.
        @State private var opened: DictationsViewModel.Entry?
        /// One the Mac hasn't got yet, asked about before it's deleted.
        @State private var deletingWaiting: Dictation?

        var body: some View {
            Page(title: DictationsCopy.title) { list }
                .toolbar { ToolbarItem(placement: .bottomBar) { DictateButton(model: speech) } }
                .searchable(text: $model.query, prompt: DictationsCopy.search)
                .task { await model.load() }
                .sheet(item: $opened) { entry in
                    BottomSheet(SharedCopy.when(entry.at)) { WholeText(words(of: entry)) }
                }
                .deleteConfirmation(
                    $model.deleting, title: { _ in DictationsCopy.deleteQuestion },
                    message: { _ in PhoneCopy.deleteMessage }
                ) { entry in Task { await model.delete(entry) } }
                .deleteConfirmation(
                    $deletingWaiting, title: { _ in DictationsCopy.deleteQuestion },
                    message: { _ in PhoneSpeechCopy.deleteWaitingNote }
                ) { dictation in Task { await speech.deleteWaiting(dictation) } }
        }

        private var list: some View {
            List {
                if let failure = model.failure { FailureNote(failure) }
                if !speech.waiting.isEmpty, model.query.isEmpty {
                    Section(PhoneSpeechCopy.waiting) {
                        ForEach(speech.waiting) { dictation in
                            row(.init(listed: dictation), canDelete: true) { deletingWaiting = dictation }
                        }
                    }
                }
                ForEach(model.days) { day in
                    Section(day.title) {
                        ForEach(day.items) { entry in row(entry, canDelete: canChange) { model.deleting = entry } }
                    }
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
            case .empty where speech.waiting.isEmpty:
                EmptyState(DictationsCopy.title, systemImage: SessionSymbol.dictation, message: DictationsCopy.empty)
            case .noMatch: EmptyState(DictationsCopy.noMatch, systemImage: "magnifyingglass")
            default: EmptyView()
            }
        }

        private func words(of entry: DictationsViewModel.Entry) -> String { entry.dictation?.text ?? entry.text }

        private func row(
            _ entry: DictationsViewModel.Entry, canDelete: Bool, onDelete: @escaping () -> Void
        ) -> some View {
            let words = words(of: entry)
            return Button {
                opened = entry
            } label: {
                DatedRow(words, when: SharedCopy.when(entry.at))
            }
            .swipeActions {
                SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete, action: onDelete)
                    .disabled(!canDelete)
                SwipeButton(DictationsCopy.copy, systemImage: CopyButton.symbol) { Clipboard.copy(words) }
            }
            .contextMenu {
                CopyButton(words, title: DictationsCopy.copy)
                DeleteAction(action: onDelete).disabled(!canDelete)
            }
        }
    }
#endif
