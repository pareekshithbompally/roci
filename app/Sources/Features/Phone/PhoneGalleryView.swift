#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// The Mac's Gallery on the iPhone: images in a grid, recordings and artifacts as rows, by day.
    struct PhoneGalleryView: View {
        @Bindable var model: GalleryViewModel
        /// Does what needs the Mac, or says why it can't be done now.
        let changeOnComputer: (() -> Void) -> Void
        @Environment(\.openDestination) private var openDestination

        var body: some View {
            Page(title: GalleryCopy.title) {
                content
                    .glyphRefresh { await model.reload() }
                    .overlay { note }
            }
            .safeAreaBar(edge: .top) { kinds }
            .toolbar {
                if model.kind == .artifact, !model.tags.isEmpty {
                    ToolbarItem(placement: .topBarTrailing) { tags }
                }
            }
            .task { await model.load() }
            .onDisappear { model.playback.pause() }
            .sheet(item: opened) { recording in
                BottomSheet(SharedCopy.when(recording.createdAt)) { player(recording) }
            }
            .deleteConfirmation($model.deleting, title: GalleryCopy.deleteQuestion, message: GalleryCopy.deleteMessage)
            { item in Task { await model.delete(item) } }
        }

        private var kinds: some View {
            Picker(GalleryCopy.title, selection: $model.kind) {
                ForEach(GalleryKind.allCases, id: \.self) { Text(GalleryCopy.kind($0)).tag($0) }
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .padding(.horizontal, Spacing.large)
            .padding(.bottom, Spacing.small)
        }

        private var tags: some View {
            Menu(GalleryCopy.tagFilter, systemImage: "line.3.horizontal.decrease") {
                Picker(GalleryCopy.tagFilter, selection: $model.tag) {
                    Text(GalleryCopy.allTags).tag(String?.none)
                    ForEach(model.tags, id: \.self) { Text($0).tag(Optional($0)) }
                }
                .pickerStyle(.inline)
            }
        }

        @ViewBuilder private var content: some View {
            if model.kind == .image { images } else { rows }
        }

        @ViewBuilder private var note: some View {
            switch model.phase {
            case .firstLoad: ProgressView()
            case .empty:
                let empty = GalleryCopy.empty(model.kind)
                EmptyState(empty.title, systemImage: GalleryCopy.symbol, message: empty.message)
            case .failed(let message) where model.items.isEmpty:
                EmptyState(message, systemImage: "exclamationmark.triangle")
            default: EmptyView()
            }
        }

        @ViewBuilder private var more: some View {
            if model.paging.hasMore {
                ProgressView().frame(maxWidth: .infinity).onAppear { model.paging.loadMore() }
            }
        }

        // MARK: Images

        private var images: some View {
            ScrollView {
                LazyVStack(alignment: .leading, spacing: Spacing.small) {
                    if let failure = model.failure { FailureNote(failure) }
                    ForEach(model.days) { day in
                        SectionHeading(day.title)
                        TileGrid { ForEach(day.items) { tile($0) } }
                            .padding(.bottom, Spacing.medium)
                    }
                    more
                }
                .padding(.horizontal, Spacing.large)
            }
            .environment(\.widthClass, .compact)
        }

        private func tile(_ item: GalleryItem) -> some View {
            Button {
                openDestination(.image(path: item.path))
            } label: {
                ImageTile(url: model.tileURL(item), label: GalleryCopy.name(item))
            }
            .buttonStyle(.plain)
            .contextMenu { actions(item) }
        }

        // MARK: Recordings and artifacts

        private var rows: some View {
            List {
                if let failure = model.failure { FailureNote(failure) }
                ForEach(model.days) { day in
                    Section(day.title) { ForEach(day.items) { row($0) } }
                }
                more
            }
            .groupedCards()
        }

        private func row(_ item: GalleryItem) -> some View {
            Group {
                if item.kind == .audio { recording(item) } else { artifact(item) }
            }
            .swipeActions {
                SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete) { askToDelete(item) }
            }
            .contextMenu { actions(item) }
        }

        private func artifact(_ item: GalleryItem) -> some View {
            Button {
                openDestination(.artifact(path: item.path))
            } label: {
                DatedRow(
                    item.title ?? GalleryCopy.kind(.artifact), excerpt: item.chatTitle.map { .init($0, ranges: []) },
                    when: SharedCopy.when(item.createdAt))
            }
        }

        /// Played on the row; pressed, it opens with its words.
        private func recording(_ item: GalleryItem) -> some View {
            HStack(spacing: Spacing.medium) {
                PlayButton(model.playback, isLoaded: model.loadedId == item.id) {
                    Task { await model.play(item.id) }
                }
                Button {
                    model.toggleDetails(item.id)
                } label: {
                    DatedRow(
                        item.text ?? GalleryCopy.kind(.audio), excerpt: item.voice.map { .init($0, ranges: []) },
                        when: GalleryCopy.length(item)
                    )
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
            }
        }

        /// The recording whose details show.
        private var opened: Binding<GalleryItem?> {
            let item = model.selection.detailsId.flatMap(model.item(id:))
            return Binding(get: { item }, set: { if $0 == nil, let item { model.closeDetails(item.id) } })
        }

        private func player(_ item: GalleryItem) -> some View {
            RecordingPlayer(model.playback, track: item.track, in: .sheet)
                .padding(Spacing.large)
                .frame(maxHeight: .infinity, alignment: .top)
                .toolbar {
                    if let text = item.text { ToolbarItem(placement: .topBarLeading) { CopyButton(text) } }
                }
        }

        @ViewBuilder private func actions(_ item: GalleryItem) -> some View {
            if let text = item.text { CopyButton(text, title: GalleryCopy.copyText) }
            if let chatId = item.chatId {
                ItemAction(GalleryCopy.openChat, systemImage: SessionSymbol.chat) {
                    openDestination(.chat(id: chatId))
                }
            }
            DeleteAction { askToDelete(item) }
        }

        private func askToDelete(_ item: GalleryItem) { changeOnComputer { model.deleting = item } }
    }

    #Preview("iPhone Gallery") {
        NavigationStack {
            PhoneGalleryView(model: GalleryViewModel(client: MockClient.demo())) { $0() }
        }
    }
#endif
