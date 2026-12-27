#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Dictations on the iPhone, those the Mac hasn't got yet first: a tap for all of the words, a swipe to copy or delete.
    struct PhoneDictationsView: View {
        @Bindable var model: DictationsViewModel
        let speech: PhoneSpeechViewModel
        let isAway: Bool
        /// Does what needs the Mac, or says why it can't be done now.
        let changeOnComputer: (() -> Void) -> Void
        @State private var opened: Whole?
        /// The row whose words were just copied.
        @State private var copied: String?
        /// One its Mac hasn't got yet, asked about before it's deleted.
        @State private var deletingKept: Dictation?

        /// A dictation shown whole.
        private struct Whole: Identifiable {
            let id: String
            let title: String
            let text: String
        }

        var body: some View {
            Page(title: DictationsCopy.title) { list }
                .searchable(text: $model.query, prompt: SharedCopy.search)
                .toolbar {
                    DefaultToolbarItem(kind: .search, placement: .bottomBar)
                    ToolbarSpacer(.fixed, placement: .bottomBar)
                    ToolbarItem(placement: .bottomBar) { DictateButton(model: speech) }
                        // It has a ground of its own.
                        .sharedBackgroundVisibility(.hidden)
                }
                .task { await model.load() }
                .task(id: copied) {
                    try? await Task.sleep(for: Motion.confirmation)
                    if !Task.isCancelled { copied = nil }
                }
                .sheet(item: $opened) { whole in BottomSheet(whole.title) { WholeText(whole.text) } }
                .deleteConfirmation(
                    $model.deleting, title: { _ in DictationsCopy.deleteQuestion },
                    message: { _ in PhoneCopy.deleteMessage }
                ) { entry in Task { await model.delete(entry) } }
                .deleteConfirmation(
                    $deletingKept, title: { _ in DictationsCopy.deleteQuestion },
                    message: {
                        speech.orphaned.contains($0)
                            ? PhoneSpeechCopy.deleteOrphanedNote : PhoneSpeechCopy.deleteWaitingNote
                    }
                ) { dictation in Task { await speech.deleteWaiting(dictation) } }
        }

        private var list: some View {
            List {
                if let failure = model.failure { FailureNote(failure) }
                if model.query.isEmpty {
                    kept(speech.waiting, title: PhoneSpeechCopy.waiting)
                    kept(speech.orphaned, title: PhoneSpeechCopy.macRemoved, note: PhoneSpeechCopy.macRemovedNote)
                }
                ForEach(lacksHits ? [] : model.days) { day in
                    Section(day.title) {
                        ForEach(day.items) { entry in row(entry) { changeOnComputer { model.deleting = entry } } }
                    }
                }
                if !lacksHits, model.paging.hasMore {
                    ProgressView().frame(maxWidth: .infinity).onAppear { model.paging.loadMore() }
                }
            }
            .groupedCards()
            .glyphRefresh(isUnderLargeTitle: true) { await model.reload() }
            .overlay { note }
        }

        /// Dictations that are only on this iPhone.
        @ViewBuilder private func kept(_ dictations: [Dictation], title: String, note: String? = nil) -> some View {
            if !dictations.isEmpty {
                Section {
                    ForEach(dictations) { dictation in
                        row(.init(listed: dictation)) { deletingKept = dictation }
                    }
                } header: {
                    Text(title)
                } footer: {
                    if let note { Text(note) }
                }
            }
        }

        private var keepsNone: Bool { speech.waiting.isEmpty && speech.orphaned.isEmpty }

        @ViewBuilder private var note: some View {
            if model.isSearching {
                SearchNote(
                    phase: model.phase, isAway: isAway, noMatch: DictationsCopy.noMatch, onTryAgain: model.reload)
            } else {
                switch model.phase {
                case .firstLoad: ProgressView()
                case .empty where keepsNone:
                    EmptyState(
                        DictationsCopy.title, systemImage: SessionSymbol.dictation, message: DictationsCopy.empty)
                case .failed(let message) where keepsNone && model.entries.isEmpty:
                    EmptyState(message, systemImage: "exclamationmark.triangle")
                default: EmptyView()
                }
            }
        }

        private var lacksHits: Bool { model.isSearching && model.phase.lacksHits(isAway: isAway) }

        private func row(_ entry: DictationsViewModel.Entry, onDelete: @escaping () -> Void) -> some View {
            Button {
                open(entry)
            } label: {
                DatedRow(
                    entry.text, ranges: entry.ranges,
                    when: copied == entry.id ? PhoneCopy.copied : SharedCopy.when(entry.at))
            }
            .swipeActions {
                SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete, action: onDelete)
                SwipeButton(DictationsCopy.copy, systemImage: CopyButton.symbol) { copy(entry) }
            }
            .contextMenu {
                ItemAction(DictationsCopy.copy, systemImage: CopyButton.symbol) { copy(entry) }
                DeleteAction(action: onDelete)
            }
        }

        private func open(_ entry: DictationsViewModel.Entry) {
            Task {
                guard let text = await model.readWhole(entry) else { return }
                opened = Whole(id: entry.id, title: SharedCopy.when(entry.at), text: text)
            }
        }

        private func copy(_ entry: DictationsViewModel.Entry) {
            Task {
                guard let text = await model.readWhole(entry) else { return }
                Clipboard.copy(text)
                copied = entry.id
            }
        }
    }
#endif
