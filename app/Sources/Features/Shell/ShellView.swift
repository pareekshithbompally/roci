#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// The main window: the sidebar (mark, search, destinations, recents, settings) beside the selected screen.
    public struct ShellView: View {
        @Bindable private var model: ShellViewModel
        @State private var renaming: SessionItem?
        @State private var newTitle = ""
        @State private var deleting: SessionItem?

        public init(model: ShellViewModel) {
            self.model = model
        }

        public var body: some View {
            NavigationSplitView {
                SidebarView(model: model, onRename: rename, onDelete: { deleting = $0 })
                    .inert(model.search != nil)
                    .navigationSplitViewColumnWidth(
                        min: Layout.sidebarMin, ideal: Layout.sidebarIdeal, max: Layout.sidebarMax
                    )
                    .toolbar {
                        if model.settings == nil {
                            // The sidebar's one button, so it has room with the sidebar hidden; Record is in the composer's +.
                            ToolbarItem {
                                Button(SharedCopy.newChat, systemImage: "square.and.pencil") { model.newChat() }
                                    .systemIcons()
                                    .help(String(localized: "New chat (⌘N)"))
                            }
                        }
                    }
            } detail: {
                // One navigation stack for the detail: a settings pane drills into its pages on it.
                NavigationStack(path: settingsPath) {
                    Page(title: pageTitle) {
                        if let settings = model.settings {
                            SettingsPaneView(model: settings)
                        } else {
                            // Moving between chats and destinations swaps the page in place, with no animation.
                            detail.transaction(value: model.page) { $0.animation = nil }
                                .environment(\.pageLoadDelay, model.pageLoadDelay)
                        }
                    }
                    .navigationDestination(for: DocumentRoute.self) { document($0) }
                    .navigationDestination(for: ImageRoute.self) { image($0) }
                    .navigationDestination(for: ArtifactRoute.self) { artifact($0) }
                    .navigationDestination(for: EntityRoute.self) { entity($0) }
                    .navigationDestination(for: RoutineRoute.self) { routine($0) }
                    .navigationDestination(for: ResultRoute.self) { result($0) }
                }
                .id(model.settings?.pane)
                .inert(model.search != nil)
            }
            // On the split view: on the stack, the pane re-read its path each frame and navigation froze (measured).
            .sidePane(model.sidePane, bar: paneBar, perform: performInPane) { pane($0) }
            .tint(Palette.accent)
            // The shell's actions every screen may ask for: open a screen, save an answer to Knowledge.
            .environment(\.openDestination) { model.open($0) }
            .environment(\.appleApps, model.appleApps)
            .environment(\.loginOffer, model.loginOffer)
            .environment(\.selfQuestion, model.selfQuestion)
            .environment(\.saveToKnowledge) { title, text in
                await model.knowledge.saveToKnowledge(title: title, text: text)
            }
            .environment(\.saveSpeech) { text in await model.gallery.saveSpeech(text) }
            .task { await model.start() }
            .overlay(alignment: .top) {
                if let search = model.search {
                    ZStack(alignment: .top) {
                        Palette.scrim.ignoresSafeArea().onTapGesture { model.closeSearch() }
                        SearchView(model: search, onChoose: { model.run($0.action) }, onClose: { model.closeSearch() })
                            .padding(.top, Layout.paletteTop)
                    }
                    .transition(.opacity)
                }
            }
            .motion(Motion.quick, value: model.search == nil)
            .alert(
                String(localized: "Couldn’t Do That"),
                isPresented: Binding(get: { model.notice != nil }, set: { if !$0 { model.notice = nil } }),
                presenting: model.notice
            ) { _ in
                Button("OK", role: .cancel) {}
            } message: { notice in
                Text(notice.text)
            }
            .alert(
                String(localized: "Couldn’t Open the Link"),
                isPresented: Binding(get: { model.linkFailure != nil }, set: { if !$0 { model.linkFailure = nil } }),
                presenting: model.linkFailure
            ) { _ in
                Button("OK", role: .cancel) {}
            } message: { sentence in
                Text(sentence)
            }
            .alert(
                renaming.map(renameTitle) ?? "",
                isPresented: Binding(get: { renaming != nil }, set: { if !$0 { renaming = nil } }), presenting: renaming
            ) { item in
                TextField(String(localized: "Title"), text: $newTitle)
                Button(String(localized: "Cancel"), role: .cancel) {}
                Button(String(localized: "Rename")) { Task { await model.rename(item, to: newTitle) } }
            }
            .deleteConfirmation($deleting, title: deleteTitle, message: deleteMessage) { item in
                Task { await model.delete(item) }
            }
            .confirmationDialog(
                model.voice.micSwitch.map { VoiceCopy.switchQuestion($0.holder) } ?? "",
                isPresented: Binding(
                    get: { model.voice.micSwitch != nil }, set: { if !$0 { model.voice.dismissSwitch() } }),
                presenting: model.voice.micSwitch
            ) { _ in
                Button(VoiceCopy.switchMic) { Task { await model.voice.confirmSwitch() } }
                Button("Cancel", role: .cancel) { model.voice.dismissSwitch() }
            } message: { request in
                Text(request.reason)
            }
            .sheet(item: Binding(get: { model.onboarding }, set: { _ in })) { onboarding in
                OnboardingView(model: onboarding, appName: model.appName)
            }
            .alert(
                VoiceCopy.permissionTitle,
                isPresented: Binding(
                    get: { model.voice.permissionOffer != nil },
                    set: { if !$0 { model.voice.dismissPermissionOffer() } }),
                presenting: model.voice.permissionOffer
            ) { _ in
                Button(VoiceCopy.openSystemSettings) { model.voice.openPermissionSettings() }
                Button("Cancel", role: .cancel) { model.voice.dismissPermissionOffer() }
            } message: { kind in
                Text(VoiceCopy.permissionMessage(kind))
            }
            .alert(
                VoiceCopy.startFailed,
                isPresented: Binding(
                    get: { model.voice.failure != nil }, set: { if !$0 { model.voice.failure = nil } }),
                presenting: model.voice.failure
            ) { failure in
                if case .openSettings(let pane) = failure.recovery {
                    Button(VoiceCopy.openSettings) { model.openSettings(pane) }
                }
                Button("OK", role: .cancel) {}
            } message: { failure in
                Text(failure.text)
            }
        }

        /// What the side pane holds: a meeting's Ask or to-do form, a to-do list's form, a file's Ask, a chat's artifacts.
        @ViewBuilder private func pane(_ shown: SurfacePane) -> some View {
            switch (model.page, shown) {
            case (let page, .artifacts):
                if let artifacts = shownArtifacts(on: page) { ArtifactPane(model: artifacts) }
            case (let page?, .ask):
                if let ask = model.askChat(on: page) { chat(ask).dotGround().id(ObjectIdentifier(ask)) }
            case (.meeting?, .form):
                if let meeting = model.shownMeeting { TodoFormContent(model: meeting.todos) }
            case (.agenda?, .form):
                TodoFormContent(model: model.agendaTodos)
            case (.entity?, .form):
                if let entity = model.shownEntity { TodoFormContent(model: entity.todos) }
            case (.routines?, .form), (.routine?, .form):
                RoutineFormContent(model: model.routines)
            default:
                EmptyView()
            }
        }

        /// The artifacts of the chat on screen; nil on any other page.
        private func shownArtifacts(on page: Destination?) -> ArtifactViewModel? {
            switch page {
            case .newChat, .chat, .result, nil: model.chatModel(for: page ?? .newChat).artifacts
            default: nil
            }
        }

        /// The pane's top row: its title (its chat's, once it has one, else what the pane is for) and its controls.
        private func paneBar(_ shown: SurfacePane) -> PaneBar {
            switch (model.page, shown) {
            case (let page, .artifacts):
                guard let artifacts = shownArtifacts(on: page) else { return PaneBar() }
                return PaneBar(
                    title: .switcher(artifacts.switcher), tabs: artifacts.tabs,
                    actions: artifacts.actions(canOpenPage: true))
            case (let page?, .ask):
                return PaneBar(
                    title: .text(askTitle(model.askChat(on: page))),
                    actions: [SurfaceAction(Self.newAsk, title: SharedCopy.newChat, systemImage: "square.and.pencil")])
            case (.meeting?, .form):
                return PaneBar(title: model.shownMeeting.map { .text(formTitle($0.todos)) })
            case (.agenda?, .form):
                return PaneBar(title: .text(formTitle(model.agendaTodos)))
            case (.entity?, .form):
                return PaneBar(title: model.shownEntity.map { .text(formTitle($0.todos)) })
            case (.routines?, .form), (.routine?, .form):
                return PaneBar(title: .text(model.routines.draft.isNew ? RoutinesCopy.new : RoutinesCopy.edit))
            default:
                return PaneBar()
            }
        }

        /// Ask's New Chat, over its pane.
        private static let newAsk = "newAsk"

        /// What the person did in the pane's top row.
        private func performInPane(_ shown: SurfacePane, _ event: SurfaceEvent) {
            switch (model.page, shown) {
            case (let page, .artifacts):
                guard let artifacts = shownArtifacts(on: page) else { return }
                if artifacts.asksForPage(event), let path = artifacts.selected?.path {
                    model.open(.artifact(path: path))
                } else {
                    artifacts.perform(event)
                }
            case (let page?, .ask) where event == .action(Self.newAsk):
                model.newAsk(on: page)
            default:
                break
            }
        }

        /// The to-do form's title: New To-do, or Edit To-do on a row.
        private func formTitle(_ todos: TodosViewModel) -> String {
            todos.draft.isNew ? TodosCopy.newTodo : TodosCopy.editTodo
        }

        /// An Ask chat's title; until it has one, Ask alone: its composer already names what it is about.
        private func askTitle(_ chat: ChatViewModel?) -> String {
            guard let title = chat?.title, !title.isEmpty else { return SharedCopy.ask }
            return title
        }

        /// The stack's root: the destination, or for a pushed page (a document, an image) the screen it was opened from.
        private var detail: some View { screen(model.pagePath.first) }

        @ViewBuilder private func screen(_ destination: Destination?) -> some View {
            switch destination {
            // One branch for both: a new chat that gets its id stays the same view, so its first send glides like the rest.
            case .newChat, .chat, nil:
                let chatModel = model.chatModel(for: destination ?? .newChat)
                chat(chatModel, isPage: true).id(ObjectIdentifier(chatModel))
            case .meeting(let id):
                MeetingView(
                    model: model.meetingModel(id: id), canLinkEvent: model.upcoming.canRead,
                    openSettings: model.openSettings, onRename: rename, onDelete: { deleting = $0 },
                    onAsk: { model.startAsk(on: .meeting(id: id)) }
                )
                .id(id)
            case .agenda:
                AgendaView(
                    tab: $model.agendaTab, tabs: model.agendaTabs, form: model.agendaTodos, overview: model.overview,
                    todos: model.todos, calendar: model.upcoming, people: model.people, record: record,
                    openSettings: { model.openSettings(.integrations) },
                    onReviewNames: { model.startChat(with: PeopleCopy.reviewQuestion) })
            case .entity:
                EmptyView()
            case .routines:
                RoutinesView(model: model.routines)
            case .routine, .result:
                EmptyView()
            case .knowledge:
                KnowledgeView(model: model.knowledge)
            case .document:
                EmptyView()
            case .library:
                GalleryView(model: model.gallery)
            case .image, .artifact:
                EmptyView()
            case .dictations:
                DictationsView(model: model.dictations)
            }
        }

        /// Records a calendar event, opening its call first when `join`: the Calendar's and the Overview's Record.
        private func record(_ event: CalendarEvent, join: Bool) {
            Task { await model.record(event, join: join) }
        }

        /// The detail's pushed pages: Settings' drill-ins, an open document, image, artifact or person.
        private var settingsPath: Binding<NavigationPath> {
            Binding(
                get: {
                    if let settings = model.settings { return settings.path }
                    var path = NavigationPath()
                    for pushed in model.pagePath.dropFirst() {
                        switch pushed {
                        case .document(let file, _): path.append(DocumentRoute(path: file))
                        case .image(let file): path.append(ImageRoute(path: file))
                        case .artifact(let file): path.append(ArtifactRoute(path: file))
                        case .entity(let id): path.append(EntityRoute(id: id))
                        case .routine(let id): path.append(RoutineRoute(id: id))
                        case .result(let chat): path.append(ResultRoute(chatId: chat))
                        default: break
                        }
                    }
                    return path
                },
                set: { path in
                    if let settings = model.settings {
                        settings.path = path
                    } else {
                        // One for each page left: a long press on Back leaves several.
                        let left = max(model.pagePath.count - 1 - path.count, .zero)
                        for _ in 0..<left { model.closePage() }
                    }
                })
        }

        /// An open document, as a page pushed on the detail's stack.
        @ViewBuilder private func document(_ route: DocumentRoute) -> some View {
            Page(title: model.knowledge.item(path: route.path)?.name ?? KnowledgeCopy.title) {
                DocumentPage(
                    model: model.knowledge, path: route.path, onBack: model.closePage,
                    onAsk: { model.startAsk(on: .document(path: route.path)) })
            }
        }

        /// An open image, as a page pushed on the detail's stack.
        @ViewBuilder private func image(_ route: ImageRoute) -> some View {
            let shown = model.gallery.viewing ?? route.path
            Page(title: model.gallery.item(path: shown).map(GalleryCopy.name) ?? GalleryCopy.title) {
                ImagePage(model: model.gallery, path: route.path, onBack: model.closePage)
            }
        }

        /// An open artifact, as a page pushed on the detail's stack.
        private func artifact(_ route: ArtifactRoute) -> some View {
            Page(title: model.artifactPage.selected?.title ?? ArtifactCopy.title) {
                ArtifactPage(model: model.artifactPage, path: route.path, onBack: model.closePage)
            }
        }

        /// An open person, organization or project, as a page pushed on the detail's stack.
        private func entity(_ route: EntityRoute) -> some View {
            let entity = model.entityModel(id: route.id)
            return Page(title: entity.title) {
                EntityPage(
                    model: entity, client: model.client, onAsk: { model.startAsk(on: .entity(id: route.id)) },
                    onShowInGraph: model.showInGraph, onRemoved: model.closePage)
            }
            .id(route.id)
        }

        /// An open routine, as a page pushed on the detail's stack.
        private func routine(_ route: RoutineRoute) -> some View {
            let routine = model.routineModel(id: route.id)
            return Page(title: routine.title) {
                RoutineView(model: routine, routines: model.routines, onBack: model.closePage)
            }
            .id(route.id)
        }

        /// A run's result, its chat as a page pushed on the detail's stack.
        private func result(_ route: ResultRoute) -> some View {
            let result = model.chatModel(for: .result(chatId: route.chatId))
            return Page(title: result.title) { chat(result, isPage: true) }
                .id(ObjectIdentifier(result))
        }

        /// A saved chat's Rename and Delete.
        private func actions(of chat: ChatViewModel) -> SessionActions? {
            model.session(of: chat).map { SessionActions(item: $0, onRename: rename, onDelete: { deleting = $0 }) }
        }

        /// The detail's title: the settings pane, the chat's name (none on the landing), else the screen's name.
        private var pageTitle: String {
            if let settings = model.settings { return settings.pane.title }
            switch model.page {
            case .newChat, nil: return model.chatModel(for: .newChat).title
            case .chat(let id): return model.chatModel(for: .chat(id: id)).title
            case .meeting(let id): return model.meetingModel(id: id).title
            case .agenda, .entity: return AgendaCopy.title
            case .routines, .routine, .result: return RoutinesCopy.title
            case .knowledge: return KnowledgeCopy.title
            case .document: return KnowledgeCopy.title
            case .library, .image, .artifact: return GalleryCopy.title
            case .dictations: return String(localized: "Dictations")
            }
        }

        /// A chat, on its own page or in an Ask panel; a page has its ⋯ actions.
        private func chat(_ chat: ChatViewModel, isPage: Bool = false) -> some View {
            ChatView(
                model: chat, appName: model.appName, showToolActivity: model.showToolActivity,
                recorder: model.recorder, focusRequest: model.composerFocusRequest, voice: model.voice,
                isPage: isPage, actions: isPage ? actions(of: chat) : nil, openSettings: model.openSettings
            ) {
                Task { await model.toggleRecording() }
            }
        }

        /// Asks for `item`'s new title, starting from its own.
        private func rename(_ item: SessionItem) {
            newTitle = item.title
            renaming = item
        }

        private func renameTitle(_ item: SessionItem) -> String {
            switch item {
            case .meeting: String(localized: "Rename Meeting")
            case .chat: String(localized: "Rename Chat")
            }
        }

        private func deleteTitle(_ item: SessionItem) -> String {
            switch item {
            case .meeting: String(localized: "Delete this meeting?")
            case .chat: String(localized: "Delete this chat?")
            }
        }

        private func deleteMessage(_ item: SessionItem) -> String {
            switch item {
            case .meeting:
                String(
                    localized:
                        "Its transcript, summary, notes, to-dos, reminders and recording are deleted. Chats about it are kept."
                )
            case .chat: String(localized: "The conversation is deleted.")
            }
        }
    }

    #Preview(
        "Window: landing", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewWindowHeight)
    ) {
        ShellView(model: ShellViewModel(client: MockClient.demo(), appName: "App"))
    }

    #Preview(
        "Window: settings", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewWindowHeight)
    ) {
        let model = ShellViewModel(client: MockClient.demo(), appName: "App")
        model.openSettings(.general)
        return ShellView(model: model)
    }

    #Preview(
        "Window: providers", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewWindowHeight)
    ) {
        let model = ShellViewModel(client: MockClient.demo(), appName: "App")
        model.openSettings(.providers)
        return ShellView(model: model)
    }

    #Preview(
        "Window: search", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewWindowHeight)
    ) {
        let model = ShellViewModel(client: MockClient.demo(), appName: "App")
        model.showSearch()
        return ShellView(model: model)
    }

    /// A document opened on the detail's stack.
    private struct DocumentRoute: Hashable {
        let path: String
    }

    /// An image opened on the detail's stack, by its app path.
    private struct ImageRoute: Hashable {
        let path: String
    }

    /// An artifact opened on the detail's stack, by its app path.
    private struct ArtifactRoute: Hashable {
        let path: String
    }

    /// A person, organization or project opened on the detail's stack.
    private struct EntityRoute: Hashable {
        let id: String
    }

    /// A routine opened on the detail's stack.
    private struct RoutineRoute: Hashable {
        let id: String
    }

    /// A run's result opened on the detail's stack, by its chat.
    private struct ResultRoute: Hashable {
        let chatId: String
    }
#endif
