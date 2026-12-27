#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Home: Dictations and the Gallery, then the chats by day, over a field that starts a new one.
    struct ChatListView: View {
        let model: PhoneViewModel
        @State private var showsActivity = false

        var body: some View {
            Page(title: PhoneCopy.chats) { list }
                // The title shares its line with the buttons.
                .toolbarTitleDisplayMode(.inlineLarge)
                .navigationSubtitle(choice == nil ? "" : model.computer.name)
                .connectionNotice(model)
                .safeAreaBar(edge: .top, spacing: .zero) {
                    if let leave = model.leaveSample {
                        StatusLine(
                            PhoneCopy.sample, isConnected: true,
                            action: PageAction(PhoneCopy.leaveSample, action: leave))
                    }
                }
                .safeAreaBar(edge: .bottom) {
                    AskBar(PhoneCopy.ask(appName: model.appName), onAsk: model.startChat) {
                        DictateButton(model: model.speech)
                    }
                }
                .toolbar { buttons }
                .bottomSheet(PhoneSpeechCopy.activity, isPresented: $showsActivity) {
                    PhoneSpeechActivityView(model: model.speech)
                }
                // Nothing is left to show.
                .onChange(of: model.speech.hasActivity) { _, isOn in if !isOn { showsActivity = false } }
        }

        /// The Macs, once there are some to choose from.
        private var choice: ComputersViewModel? { model.computers.flatMap { $0.isChoice ? $0 : nil } }

        @ToolbarContentBuilder private var buttons: some ToolbarContent {
            if model.speech.hasActivity {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        showsActivity = true
                    } label: {
                        PhoneActivityMark(model: model.speech)
                    }
                    .accessibilityLabel(PhoneSpeechCopy.activity)
                }
                ToolbarSpacer(.fixed, placement: .topBarTrailing)
            }
            ToolbarItemGroup(placement: .topBarTrailing) {
                if let choice {
                    ComputerMenu(model: model, computers: choice) { Image(systemName: "laptopcomputer") }
                }
                Button(SharedCopy.search, systemImage: "magnifyingglass", action: model.openSearch)
                Button(PhoneCopy.settings, systemImage: "gearshape") { model.path.append(.settings) }
            }
        }

        private var list: some View {
            List {
                Section {
                    NavigationLink(value: PhoneViewModel.Screen.dictations) {
                        GlyphRow(DictationsCopy.title, glyph: .symbol(SessionSymbol.dictation))
                    }
                    NavigationLink(value: PhoneViewModel.Screen.gallery) {
                        GlyphRow(GalleryCopy.title, glyph: .symbol(GalleryCopy.symbol))
                    }
                }
                ForEach(model.days) { day in
                    Section(day.title) { ForEach(day.items) { row($0) } }
                }
                if model.paging.hasMore {
                    ProgressView().frame(maxWidth: .infinity).onAppear { model.paging.loadMore() }
                }
            }
            .groupedCards()
            .glyphRefresh { await model.refresh() }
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
                    DatedRow(item.title, when: SharedCopy.when(item.at))
                }
                .swipeActions {
                    SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete) { model.askToDelete(item) }
                    SwipeButton(SharedCopy.renameEllipsis, systemImage: "pencil") { model.askToRename(item) }
                }
                .contextMenu { model.actions(for: item) }
            }
        }
    }

    extension PhoneViewModel {
        /// A chat's Rename and Delete, on its row and on its page.
        func actions(for item: SessionItem) -> SessionActions {
            SessionActions(item: item, onRename: askToRename, onDelete: askToDelete)
        }
    }

    extension View {
        /// What Rename and Delete ask, over whatever page they were chosen on.
        func asksAboutChats(_ model: PhoneViewModel) -> some View { modifier(ChatQuestions(model: model)) }
    }

    private struct ChatQuestions: ViewModifier {
        @Bindable var model: PhoneViewModel

        func body(content: Content) -> some View {
            content
                .deleteConfirmation(
                    $model.deleting, title: { String(localized: "Delete “\($0.title)”?") },
                    message: { _ in PhoneCopy.deleteMessage }
                ) { item in Task { await model.delete(item) } }
                .alert(
                    String(localized: "Rename Chat"),
                    isPresented: Binding(get: { model.renaming != nil }, set: { if !$0 { model.renaming = nil } }),
                    presenting: model.renaming
                ) { item in
                    TextField(String(localized: "Name"), text: $model.newTitle)
                    Button(SharedCopy.cancel, role: .cancel) {}
                    Button(String(localized: "Rename")) { Task { await model.rename(item, to: model.newTitle) } }
                }
        }
    }
#endif
