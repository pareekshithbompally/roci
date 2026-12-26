#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Home: Dictations, then the chats by day.
    struct ChatListView: View {
        @Bindable var model: PhoneViewModel
        @State private var newTitle = ""

        var body: some View {
            Page(title: PhoneCopy.chats) { list }
                .connectionNote(model.problem)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button(PhoneCopy.settings, systemImage: "gearshape") { model.path.append(.settings) }
                    }
                    ToolbarSpacer(.flexible, placement: .bottomBar)
                    ToolbarItem(placement: .bottomBar) {
                        Button(SharedCopy.newChat, systemImage: "square.and.pencil", action: model.startChat)
                    }
                }
                .deleteConfirmation(
                    $model.deleting, title: { String(localized: "Delete “\($0.title)”?") },
                    message: { _ in PhoneCopy.deleteMessage }
                ) { item in Task { await model.delete(item) } }
                .alert(
                    String(localized: "Rename Chat"),
                    isPresented: Binding(get: { model.renaming != nil }, set: { if !$0 { model.renaming = nil } }),
                    presenting: model.renaming
                ) { item in
                    TextField(String(localized: "Name"), text: $newTitle)
                    Button(String(localized: "Cancel"), role: .cancel) {}
                    Button(String(localized: "Rename")) { Task { await model.rename(item, to: newTitle) } }
                }
        }

        private var list: some View {
            List {
                Section {
                    NavigationLink(value: PhoneViewModel.Screen.dictations) {
                        Label(DictationsCopy.title, systemImage: SessionSymbol.dictation)
                    }
                }
                ForEach(model.days) { day in
                    Section(day.title) { ForEach(day.items) { row($0) } }
                }
                if model.paging.hasMore {
                    ProgressView().frame(maxWidth: .infinity).onAppear { model.paging.loadMore() }
                }
            }
            .glyphRefresh(isUnderLargeTitle: true) { await model.refresh() }
            .overlay { note }
        }

        @ViewBuilder private var note: some View {
            switch model.phase {
            case .firstLoad where model.problem == nil: ProgressView()
            case .empty:
                EmptyState(
                    String(localized: "No chats yet"), systemImage: SessionSymbol.chat, message: PhoneCopy.noChats)
            default: EmptyView()
            }
        }

        @ViewBuilder private func row(_ item: SessionItem) -> some View {
            if case .chat(let chat) = item {
                NavigationLink(value: PhoneViewModel.Screen.chat(id: chat.id)) {
                    HStack(spacing: Spacing.small) {
                        Text(item.title).lineLimit(2)
                        Spacer(minLength: Spacing.small)
                        Text(SharedCopy.when(item.at))
                            .font(Typography.callout)
                            .foregroundStyle(Palette.secondaryText)
                            .fixedSize()
                    }
                }
                .swipeActions {
                    Button(SharedCopy.delete, systemImage: "trash", role: .destructive) { model.deleting = item }
                    Button(SharedCopy.renameEllipsis, systemImage: "pencil") { rename(item) }
                }
                .contextMenu { SessionActions(item: item, onRename: rename) { model.deleting = $0 } }
            }
        }

        private func rename(_ item: SessionItem) {
            newTitle = item.title
            model.renaming = item
        }
    }
#endif
