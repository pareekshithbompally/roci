#if os(macOS)
    import Client
    import Foundation
    import Observation
    import UI

    /// The main window's state: where it is, the sidebar's history, the recorder.
    @Observable @MainActor
    public final class ShellViewModel {
        public let client: any BackendClient
        public let appName: String
        /// macOS beyond the backend: permissions, System Settings, Finder, other apps (ADR 0026).
        public let system: any SystemServices
        public let capabilities: Capabilities

        public var destination: Destination? = .newChat {
            didSet {
                bringOpenDetailForward()
                if case .agenda(let tab) = destination { agendaTab = tab }
                if destination != oldValue { turn() }
            }
        }
        /// Agenda's tab: the page's own state, as a meeting's tab is; the sidebar's Agenda row opens it again.
        public var agendaTab = AgendaTab.overview
        /// The to-do list Agenda's ＋ adds to and its pane's form edits: the Overview's own rows there, else To-dos.
        public var agendaTodos: TodosViewModel { agendaTab == .overview ? overview.todos : todos }
        /// The page drawn: `destination`, once its first view is ready or has kept the page before waiting long enough.
        public var page: Destination? { pagePath.last }
        /// The screen at the stack's root, then the pages pushed over it; the last is the one drawn.
        public private(set) var pagePath: [Destination] = [.newChat]
        /// How long the page shows nothing while it loads: none once it was held for (`Motion.pageHold`).
        public private(set) var pageLoadDelay = Motion.placeholderDelay
        /// Draws a slow page with its placeholders once the hold is over.
        private var turning: Task<Void, Never>?
        /// The window's side pane: what it holds and what the page on screen offers.
        public let sidePane = SidePane()
        /// The artifact open as a full page.
        public let artifactPage: ArtifactViewModel
        /// The ⌘K palette, while it is open.
        public private(set) var search: SearchViewModel?
        /// Recents: meetings and chats, newest first, a page at a time.
        private let recents: PagedList<SessionItem, ItemCursor, Void>
        public var history: [SessionItem] { recents.items }
        /// Where Recents stand, for the sidebar's `PhasedList`.
        public var historyPhase: ListPhase { recents.phase() }
        /// Recents page in as the sidebar scrolls.
        public var historyPaging: Paging { recents.paging() }
        public private(set) var recorder: RecorderState = .idle {
            didSet { recordingClock = Self.clock(of: recorder) }
        }
        /// The running recording's time as of its last read (the activity row's and the menu bar's clock).
        public private(set) var recordingClock: MeetingDock.Clock?
        /// The live work the sidebar's activity button shows.
        public let activity: ActivityModel
        /// The menu bar item's menu.
        public let menuBar: MenuBarMenuModel
        /// A failure to show briefly (start or stop failed).
        public var notice: ClientError?
        /// A link the app couldn't follow (its meeting is gone), as the sentence to show.
        public var linkFailure: String?
        /// Dictation in the chat composer.
        public let voice: VoiceViewModel
        public let dictations: DictationsViewModel
        public let people: PeopleViewModel
        public let knowledge: KnowledgeViewModel
        public let gallery: GalleryViewModel
        public let upcoming: CalendarViewModel
        public let todos: TodosViewModel
        public let overview: OverviewViewModel
        public let routines: RoutinesViewModel
        /// The new chat page's suggestions.
        public let startCards: StartCardsModel
        /// Open at Login, offered with the first routine turned on.
        public let loginOffer: LoginOffer
        /// Which person the user is, asked until they say.
        let selfQuestion: SelfQuestionModel

        /// Settings, open in the window (the sidebar shows its panes); nil while the app is showing.
        public private(set) var settings: SettingsViewModel? {
            didSet { if (settings == nil) != (oldValue == nil) { sidePane.pageChanged() } }
        }

        /// Tool calls show in replies (General › Tool Activity).
        public private(set) var showToolActivity = true

        private var listening: Task<Void, Never>?
        /// Agenda's tabs, read once from the start and kept current by events, so a tab shows at once: never re-read on
        /// a switch (the sidebar shows the Overview's count).
        private var followingAgenda: Task<Void, Never>?
        /// The detail screens kept in memory, the one opened last first: chats, Ask chats and meeting pages.
        private var details: [Detail] = []
        /// How many details stay in memory; opening one more releases the oldest that may go.
        public static let detailLimit = 10
        private var draftChat: ChatViewModel?
        /// The chat models as last read, so a new chat names its model from its first frame.
        private var knownModels: ChatViewModel.Models?
        /// What a pushed page (a document, an image, a person) was opened from, the screen at the root first.
        private var returns: [Destination] = []

        /// `inserter`: pastes dictations into other apps; nil leaves the system-wide dictation shortcut doing nothing.
        public init(
            client: any BackendClient, appName: String, system: any SystemServices = PreviewSystemServices(),
            inserter: (any TextInserter)? = nil
        ) {
            self.client = client
            self.appName = appName
            self.system = system
            capabilities = client.capabilities()
            recents = PagedList(failure: String(localized: "Recents couldn't load")) { after, limit in
                let items = try await client.listItems(before: after, limit: limit, filter: ItemFilter())
                return .resuming(items, limit: limit, cursor: \.cursor)
            }
            voice = VoiceViewModel(client: client, system: system, inserter: inserter)
            activity = ActivityModel(client: client)
            menuBar = MenuBarMenuModel(client: client)
            dictations = DictationsViewModel(client: client)
            people = PeopleViewModel(client: client)
            knowledge = KnowledgeViewModel(client: client)
            gallery = GalleryViewModel(client: client)
            artifactPage = ArtifactViewModel(client: client)
            upcoming = CalendarViewModel(client: client, system: system)
            todos = TodosViewModel(client: client)
            overview = OverviewViewModel(client: client)
            startCards = StartCardsModel(client: client)
            loginOffer = LoginOffer(system: system)
            selfQuestion = SelfQuestionModel(client: client)
            routines = RoutinesViewModel(client: client, loginOffer: loginOffer)
            voice.stopRecording = { [weak self] in await self?.stopRecording(saveForLater: false) }
            startCards.take = { [weak self] in await self?.take($0) }
        }

        /// Loads the first page and the recorder, then follows the backend's events (once; a later call only reloads).
        public func start() async {
            await reloadHistory()
            recorder = (try? await client.getRecorderState()) ?? .idle
            await activity.reload()
            // Meetings a quit or crash stopped mid-step carry on (Rust resumes them).
            _ = try? await client.recoverMeetings()
            await readGeneral()
            guard listening == nil else { return }
            followingAgenda = Task { [overview, todos, upcoming, people, selfQuestion] in
                await withDiscardingTaskGroup { group in
                    group.addTask { await overview.follow() }
                    group.addTask { await todos.load() }
                    group.addTask { await upcoming.load() }
                    group.addTask { await people.follow() }
                    group.addTask { await selfQuestion.follow() }
                }
            }
            let events = client.events()
            listening = Task { [weak self] in
                for await event in events {
                    await self?.receive(event)
                }
            }
        }

        public func stop() {
            listening?.cancel()
            listening = nil
            followingAgenda?.cancel()
            followingAgenda = nil
        }

        // MARK: Commands

        public func newChat() {
            settings = nil
            if let models = (draftChat ?? details.lazy.compactMap(\.chat).first)?.models { knownModels = models }
            draftChat = nil
            destination = .newChat
        }

        /// The chat Ask opened on `page`, once it was started.
        public func askChat(on page: Destination) -> ChatViewModel? { chat(.ask(page.item)) }

        /// Starts the chat about what `page` shows, unless it has one.
        public func startAsk(on page: Destination) {
            guard askChat(on: page) == nil, let context = askContext(of: page) else { return }
            keep(.ask(page.item), .chat(ChatViewModel(client: client, context: context, models: knownModels)))
        }

        /// Starts the chat about what `page` shows afresh (Ask's New Chat); the one before stays in the history.
        public func newAsk(on page: Destination) {
            release { $0.key == .ask(page.item) }
            startAsk(on: page)
        }

        /// What Ask is about on `page`; nil where there is no Ask, or before the page is read.
        private func askContext(of page: Destination) -> ChatContext? {
            switch page {
            case .meeting(let id): meetingModel(id: id).detail.map { .meeting(id: id, title: $0.row.title) }
            case .entity(let id): entityModel(id: id).detail.map { .entity($0.entity) }
            case .document(let path, _):
                knowledge.item(path: path).map(ChatContext.document)
            default: nil
            }
        }

        /// Writes what is still on its way before the app quits: every kept meeting's notes.
        public func finishWrites() async {
            for meeting in details.compactMap(\.meeting) { await meeting.notes.flush() }
            await knowledge.finishWrites()
        }

        /// The page of meeting `id`: the same instance while it is kept.
        public func meetingModel(id: String) -> MeetingViewModel {
            if let model = details.first(where: { $0.key == .meeting(id) })?.meeting { return model }
            let model = MeetingViewModel(client: client, id: id)
            keep(.meeting(id), .meeting(model))
            return model
        }

        /// The page of the person, organization or project `id`: the same instance while it is kept.
        public func entityModel(id: String) -> EntityViewModel {
            if let model = details.first(where: { $0.key == .entity(id) })?.entity { return model }
            let model = EntityViewModel(client: client, id: id)
            keep(.entity(id), .entity(model))
            return model
        }

        /// The page of routine `id`: the same instance while it is kept.
        public func routineModel(id: String) -> RoutineViewModel {
            if let model = details.first(where: { $0.key == .routine(id) })?.routine { return model }
            let model = RoutineViewModel(client: client, id: id)
            keep(.routine(id), .routine(model))
            return model
        }

        /// The chat for `destination` (`.newChat`, `.chat` or `.result`): the same instance each time it is shown while it is kept.
        public func chatModel(for destination: Destination) -> ChatViewModel {
            if let id = destination.chatId {
                // A chat started from a meeting's or document's Ask is that same chat.
                if let model = details.first(where: { $0.key == .chat(id) || $0.chat?.sessionId == id })?.chat {
                    return model
                }
                let model = ChatViewModel(client: client, sessionId: id)
                keep(.chat(id), .chat(model))
                return model
            }
            if let draftChat { return draftChat }
            let model = ChatViewModel(client: client, models: knownModels)
            model.onCreated = { [weak self, weak model] id in
                guard let self, let model else { return }
                draftChat = nil
                keep(.chat(id), .chat(model))
                if self.destination == .newChat { self.destination = .chat(id: id) }
            }
            draftChat = model
            return model
        }

        /// The meeting on screen, as kept; read only, so drawing the window never creates or reorders a detail.
        public var shownMeeting: MeetingViewModel? {
            guard case .meeting(let id)? = page else { return nil }
            return details.first { $0.key == .meeting(id) }?.meeting
        }

        /// The person, organization or project on screen, as kept; read only, as `shownMeeting` is.
        public var shownEntity: EntityViewModel? {
            guard case .entity(let id)? = page else { return nil }
            return details.first { $0.key == .entity(id) }?.entity
        }

        // MARK: Retention

        /// A detail kept in memory: which screen it is, and its model.
        private struct Detail {
            /// A chat by id, a page's Ask chat, a meeting page, a person's, or a routine's.
            enum Key: Equatable {
                case chat(String), ask(Destination), meeting(String), entity(String), routine(String)
            }

            enum Model {
                case chat(ChatViewModel), meeting(MeetingViewModel), entity(EntityViewModel), routine(RoutineViewModel)
            }

            let key: Key
            let model: Model

            var chat: ChatViewModel? { if case .chat(let chat) = model { chat } else { nil } }
            var meeting: MeetingViewModel? { if case .meeting(let meeting) = model { meeting } else { nil } }
            var entity: EntityViewModel? { if case .entity(let entity) = model { entity } else { nil } }
            var routine: RoutineViewModel? { if case .routine(let routine) = model { routine } else { nil } }
        }

        /// The kept chat under `key`.
        private func chat(_ key: Detail.Key) -> ChatViewModel? {
            details.first { $0.key == key }?.chat
        }

        /// Keeps a new detail as the one opened last, then releases the oldest beyond `detailLimit`.
        private func keep(_ key: Detail.Key, _ model: Detail.Model) {
            details.insert(Detail(key: key, model: model), at: .zero)
            releaseDetails(beyond: Self.detailLimit)
        }

        /// The details now on screen (a page and its Ask) move to the front, the ones opened last.
        private func bringOpenDetailForward() {
            details = details.filter(isShown) + details.filter { !isShown($0) }
            releaseDetails(beyond: Self.detailLimit)
        }

        /// Releases the oldest details until at most `limit` are kept, never one that must stay (`mustStay`).
        private func releaseDetails(beyond limit: Int) {
            var index = details.count - 1
            while details.count > limit, index >= .zero {
                if !mustStay(details[index]) { release(at: index) }
                index -= 1
            }
        }

        /// Releases the details `matching` (a fresh Ask, a deleted chat); panels stay as they are.
        private func release(where matching: (Detail) -> Bool) {
            for index in details.indices.reversed() where matching(details[index]) {
                release(at: index)
            }
        }

        /// Lets a detail go (its listeners stop); a page whose Ask chat went starts it again as it appears.
        private func release(at index: Int) {
            let detail = details.remove(at: index)
            detail.chat?.stop()
            detail.meeting?.stop()
        }

        /// Never released: the detail on screen, a chat streaming, a meeting recording or with notes not saved (saved now).
        private func mustStay(_ detail: Detail) -> Bool {
            if isShown(detail) { return true }
            if let chat = detail.chat { return chat.isStreaming }
            guard let meeting = detail.meeting else { return false }
            if meeting.notes.hasUnsaved { Task { await meeting.notes.flush() } }
            return meeting.id == recorder.meetingId || meeting.notes.hasUnsaved
        }

        /// Whether `detail` is on screen, under a pushed page or coming: its chat or page, or the page its Ask sits on.
        private func isShown(_ detail: Detail) -> Bool {
            isShown(detail, on: destination) || pagePath.contains { isShown(detail, on: $0) }
        }

        private func isShown(_ detail: Detail, on destination: Destination?) -> Bool {
            if let id = detail.chat?.sessionId, destination?.chatId == id { return true }
            switch (detail.key, destination) {
            case (.ask(let page), let open?): return page == open.item
            case (.meeting(let id), .meeting(let open)?): return id == open
            case (.entity(let id), .entity(let open)?): return id == open
            case (.routine(let id), .routine(let open)?): return id == open
            default: return false
            }
        }

        /// The system is short of memory: every detail released but those that must stay; lists off screen cut back.
        public func releaseMemory() {
            releaseDetails(beyond: .zero)
            Task { await trimHiddenLists() }
        }

        private func trimHiddenLists() async {
            let shown = destination?.section
            if shown != .dictations { await dictations.trimToFirstPage() }
            if shown != .knowledge { await knowledge.trimToFirstPage() }
            if shown != .routines { await routines.trimToFirstPage() }
            if shown != .library { await gallery.trimToFirstPage() }
            if shown?.isAgenda != true || agendaTab != .todos { await todos.trimToFirstPage() }
        }

        public func open(_ destination: Destination) {
            // On Agenda, a link to a tab only shows it, as a pick does: no page turns.
            if case .agenda(let tab) = destination, settings == nil, case .agenda? = page {
                return agendaTab = tab
            }
            if case .document(let path, let place) = destination { knowledge.point(to: place, in: path) }
            // Without its place, a source in the document on screen moves it and turns no page.
            let opened = destination.item
            let wasInSettings = settings != nil
            settings = nil
            if opened.isPushed, let from = self.destination, from != opened {
                returns = from.isPushed ? returns + [from] : [from]
            }
            self.destination = opened
            // Out of Settings there is no page on screen to hold.
            if wasInSettings { place() }
        }

        // MARK: Turning the page

        /// Turns to `destination`: at once when its first view is ready.
        private func turn() {
            turning?.cancel()
            // Back has already left a pushed page for the one under it.
            let isBack = pagePath.dropLast().last == destination
            guard !isBack, let target = destination, !isReady(target) else { return place() }
            turning = Task { [weak self] in
                try? await Task.sleep(for: Motion.pageHold)
                if !Task.isCancelled { self?.place(loadDelay: .zero) }
            }
            Task { [weak self] in
                await self?.prepare(target)
                if self?.destination == target { self?.place() }
            }
        }

        /// Draws the page at `destination`.
        private func place(loadDelay: Duration = Motion.placeholderDelay) {
            turning?.cancel()
            pageLoadDelay = loadDelay
            guard let destination, page != destination else { return }
            sidePane.pageChanged()
            pagePath = destination.isPushed ? (returns.isEmpty ? [destination.section] : returns) : []
            pagePath.append(destination)
        }

        /// `destination` can show whole now: opened before, or nothing to read.
        func isReady(_ destination: Destination) -> Bool {
            switch destination {
            case .chat, .result: !chatModel(for: destination).isLoading
            case .meeting(let id): !meetingModel(id: id).isOpening
            case .entity(let id): !entityModel(id: id).isOpening
            case .routine(let id): !routineModel(id: id).isOpening
            case .routines: routines.phase.stage != .loading
            case .knowledge: knowledge.phase.stage != .loading
            case .library: gallery.phase.stage != .loading
            case .dictations: dictations.phase.stage != .loading
            case .newChat, .agenda, .document, .image, .artifact: true
            }
        }

        /// Reads `destination`'s first view.
        private func prepare(_ destination: Destination) async {
            switch destination {
            case .chat, .result: await chatModel(for: destination).prepare()
            case .meeting(let id): await meetingModel(id: id).prepare()
            case .entity(let id): await entityModel(id: id).reload()
            case .routine(let id): await routineModel(id: id).reload()
            case .routines: await routines.load()
            case .knowledge: await knowledge.load()
            case .library: await gallery.load()
            case .dictations: await dictations.load()
            case .newChat, .agenda, .document, .image, .artifact: break
            }
        }

        /// Leaves a pushed page (a document, an image, a person) for what it was opened from.
        public func closePage() {
            let back = returns.popLast() ?? destination?.section
            settings = nil
            destination = back
        }

        /// Asks the chat on screen to focus its composer; the chat view watches it.
        public private(set) var composerFocusRequest = 0

        /// Runs a shortcut's command (the menu, a system-wide hot key). Showing the window is the app's own part.
        public func perform(_ command: AppShortcut.Command) async {
            switch command {
            case .search: showSearch()
            case .focusComposer: focusComposer()
            case .newChat: newChat()
            case .openSettings: openSettings()
            case .leaveSettings: closeSettings()
            case .toggleRecording: await toggleRecording()
            case .dictateAnywhere: await voice.toggleAnywhere()
            case .showWindow: break
            }
        }

        /// Focuses the chat composer, leaving Settings or another screen for a new chat first.
        public func focusComposer() {
            closeSettings()
            switch destination {
            case .newChat, .chat: break
            default: newChat()
            }
            composerFocusRequest += 1
        }

        /// Opens Settings in the window, at `pane`.
        public func openSettings(_ pane: SettingsPane = .general) {
            if let settings {
                settings.pane = pane
                return
            }
            // Kept while the app runs: a pane opened again shows its last values at once and refreshes in place.
            let model = keptSettings ?? SettingsViewModel(client: client, appName: appName, system: system, pane: pane)
            model.pane = pane
            if keptSettings == nil {
                keptSettings = model
                Task { await model.load() }
            }
            settings = model
        }

        private var keptSettings: SettingsViewModel?

        /// Back to the app from Settings.
        public func closeSettings() {
            settings = nil
        }

        /// Opens the ⌘K palette on the recent items and the commands.
        public func showSearch(for words: String = "") {
            let palette = SearchViewModel(client: client, recents: history, commands: paletteCommands)
            if !words.isEmpty { palette.query = words }
            search = palette
        }

        public func closeSearch() {
            search = nil
        }

        /// Runs a palette row and closes the palette.
        public func run(_ action: PaletteItem.Action) {
            closeSearch()
            switch action {
            case .open(let destination): open(destination)
            case .openDictation(let id):
                dictations.reveal(id)
                open(.dictations)
            case .newChat: newChat()
            case .toggleRecording: Task { await toggleRecording() }
            case .openSettings: openSettings()
            }
        }

        /// The palette's commands: actions, then destinations.
        var paletteCommands: [PaletteItem] {
            let actions = [
                PaletteItem(
                    id: "new-chat", title: SharedCopy.newChat, systemImage: "square.and.pencil",
                    keys: ["⌘", "N"],
                    action: .newChat),
                PaletteItem(
                    id: "record",
                    title: recorder.meetingId == nil
                        ? String(localized: "Start Recording") : String(localized: "Stop Recording"),
                    systemImage: "record.circle", keys: ["⌥", "⇧", "R"], action: .toggleRecording),
                PaletteItem(
                    id: "settings", title: String(localized: "Settings"), systemImage: "gearshape", keys: ["⌘", ","],
                    action: .openSettings),
            ]
            let destinations: [(Destination, String, String)] =
                agendaTabs.map { (.agenda($0), AgendaCopy.tab($0), AgendaCopy.symbol($0)) } + [
                    (.routines, RoutinesCopy.title, RoutinesCopy.symbol),
                    (.knowledge, KnowledgeCopy.title, SessionSymbol.knowledge),
                    (.library, String(localized: "Gallery"), GalleryCopy.symbol),
                    (.dictations, String(localized: "Dictations"), "mic"),
                ]
            return actions
                + destinations.map {
                    PaletteItem(id: "go-\($0.1)", title: $0.1, systemImage: $0.2, action: .open($0.0))
                }
        }

        /// A new chat with `question` in its composer, never sent: a link or a page's Ask runs no prompt without the user.
        public func startChat(with question: String) {
            newChat()
            chatModel(for: .newChat).draft = TokenText(question)
            composerFocusRequest += 1
        }

        /// Agenda's tabs on this Mac: Calendar only where calendars can be read (when off, its tab says how to turn it on).
        public var agendaTabs: [AgendaTab] {
            capabilities.calendar ? AgendaTab.allCases : AgendaTab.allCases.filter { $0 != .calendar }
        }

        /// The sidebar's Agenda row: the tab shown last.
        public func openAgenda() {
            open(.agenda(agendaTab))
        }

        /// People & Projects' graph with `id` lit.
        public func showInGraph(_ id: String) {
            people.reveal(id)
            open(.agenda(.people))
        }

        /// Runs one of the app's links. Showing the window is the app's own part.
        public func run(_ action: UrlAction) async {
            switch action {
            case .record: if recorder.meetingId == nil { await startRecording(title: nil) }
            case .stop: if recorder.meetingId != nil { await stopRecording(saveForLater: false) }
            case .show: break
            case .settings: openSettings()
            case .ask(let question):
                startChat(with: question)
            case .meeting(let id):
                if (try? await client.getMeeting(id: id)) != nil {
                    open(.meeting(id: id))
                } else {
                    linkFailure = String(localized: "That meeting isn’t in \(appName).")
                }
            }
        }

        /// Saves a to-do from outside the window, due on `due`'s day; false when `text` is blank.
        public func addTodo(text: String, due: Date?) async throws -> Bool {
            var draft = TodoDraft()
            draft.text = text
            if let due {
                draft.hasDate = true
                draft.date = due
            }
            guard draft.canSave else { return false }
            try await client.saveTodo(draft.input(newId: UUID().uuidString))
            return true
        }

        /// Starts a recording with the capture source from Settings › General, or stops the one running.
        public func toggleRecording() async {
            if recorder.meetingId != nil {
                await stopRecording(saveForLater: false)
            } else {
                await startRecording(title: nil)
            }
        }

        public func startRecording(title: String?, calendarEvent: CalendarEvent? = nil) async {
            // The capture source is Settings › General's: Rust applies it, and keeps the event's details with the meeting.
            let input = RecordInput(title: title ?? Self.defaultTitle(), calendarEvent: calendarEvent)
            do {
                switch try await client.startRecording(input) {
                case .started(let id):
                    recorder = (try? await client.getRecorderState()) ?? recorder
                    destination = .meeting(id: id)
                case .missingPermission(let kind, let state):
                    // The one permission handler, shared with dictation.
                    await voice.askForPermission(kind, state) { [weak self] in
                        await self?.startRecording(title: title, calendarEvent: calendarEvent)
                    }
                }
            } catch let error as ClientError {
                let asked = voice.askToSwitch(error) { [weak self] in
                    await self?.startRecording(title: title, calendarEvent: calendarEvent)
                }
                if !asked { notice = error }
            } catch {}
        }

        /// Records a calendar meeting: its title and attendees go with the recording; `join` opens its call link first.
        public func record(_ event: CalendarEvent, join: Bool) async {
            if join, let link = event.meetingUrl.flatMap(URL.init(string:)) { system.open(link) }
            guard recorder.meetingId == nil else { return }
            let title = event.title.trimmingCharacters(in: .whitespaces)
            await startRecording(
                title: title.isEmpty ? String(localized: "Meeting") : title, calendarEvent: event)
        }

        /// Does what a suggestion on the new chat page offers.
        private func take(_ card: StartCard) async {
            switch card {
            case .meeting(let upcoming): await take(upcoming)
            case .approval(let run), .result(let run):
                if let chat = run.chatId { open(.result(chatId: chat)) }
            case .todo(let todo): await complete(todo)
            case .firstRecording: await startRecording(title: nil)
            case .connectCalendar: openSettings(.integrations)
            case .morningPlan(let id): open(.routine(id: id))
            }
        }

        private func take(_ upcoming: UpcomingEvent) async {
            switch upcoming.startOffer {
            case .record(let join): await record(upcoming.event, join: join)
            case .open(let meeting): open(.meeting(id: meeting))
            case .brief: startChat(with: StartCopy.briefQuestion(upcoming.event.title))
            }
        }

        private func complete(_ todo: TodoItem) async {
            do {
                try await client.setTodoCompleted(id: todo.id, completed: true)
            } catch let error as ClientError {
                notice = error
            } catch {}
        }

        /// The first-run setup, while it shows (until finished or skipped; Settings › General runs it again).
        public private(set) var onboarding: OnboardingViewModel?

        /// The app came forward: screens blocked on a permission read again (it may have changed in System Settings).
        public func noteAppActive() async {
            await upcoming.refreshIfBlocked()
        }

        /// A meeting is recording (quitting asks first).
        public var isRecording: Bool { recorder.meetingId != nil }
        /// The microphone is in use: a meeting records or a dictation runs (the menu bar icon's red dot).
        public var isCapturing: Bool { isRecording || voice.isActive }

        /// The switches the window follows: tool activity, and the first-run setup while it isn't done.
        private func readGeneral() async {
            guard let general = try? await client.getGeneral() else { return }
            showToolActivity = !general.hideToolCalls
            guard !general.onboarded, onboarding == nil else { return }
            onboarding = OnboardingViewModel(client: client, system: system) { [weak self] pane in
                self?.onboarding = nil
                if let pane { self?.openSettings(pane) }
            }
        }

        /// Pauses the running recording, or resumes it.
        public func togglePause() async {
            do {
                if recorder.isPaused { try await client.resumeRecording() } else { await client.pauseRecording() }
                recorder = (try? await client.getRecorderState()) ?? recorder
            } catch let error as ClientError {
                notice = error
            } catch {}
        }

        public func stopRecording(saveForLater: Bool) async {
            do {
                _ = try await client.stopRecording(saveForLater: saveForLater)
                recorder = .idle
            } catch let error as ClientError {
                notice = error
            } catch {}
        }

        /// What the chat's cards about Apple's apps show and open.
        var appleApps: AppleApps {
            AppleApps(
                appName: appName,
                icon: { [system] app in IntegrationApps.bundleId(app.integration).flatMap(system.icon(bundleId:)) },
                openNote: { [weak self] id in Task { await self?.openNote(id) } },
                openSettings: { [system] app in
                    IntegrationApps.permission(app.integration).map { system.openSettings($0.settingsPane) }
                })
        }

        private func openNote(_ id: String) async {
            do {
                try await client.showAppleNote(id: id)
            } catch let error as ClientError {
                notice = error
            } catch {}
        }

        /// An activity row's button: recording and opening run here, downloads in `activity`.
        public func run(_ action: ActivityAction, on item: ActivityItem) async {
            switch action {
            case .pause, .resume: await togglePause()
            case .stop:
                if item.kind == .routine {
                    await stopRun(item.subjectId)
                } else {
                    await stopRecording(saveForLater: false)
                }
            case .open:
                if item.kind == .routine {
                    if let chat = try? await client.getRun(id: item.subjectId).chatId { open(.result(chatId: chat)) }
                } else {
                    open(item.kind == .import ? .knowledge : .meeting(id: item.subjectId))
                }
            case .cancel, .retry: await activity.run(action, on: item)
            }
        }

        private func stopRun(_ id: String) async {
            do {
                try await client.stopRun(id: id)
            } catch let error as ClientError {
                notice = error
            } catch {}
        }

        // MARK: History

        public func rename(_ item: SessionItem, to title: String) async {
            let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !title.isEmpty else { return }
            do {
                switch item {
                case .meeting(let meeting): try await client.renameMeeting(id: meeting.id, title: title)
                case .chat(let chat):
                    try await client.renameChat(id: chat.id, title: title)
                    details.first { $0.chat?.sessionId == chat.id }?.chat?.rename(to: title)
                }
                recents.update(item.id) { $0 = $0.renamed(title) }
            } catch let error as ClientError {
                notice = error
            } catch {}
        }

        /// Deletes the meeting (with its transcript, summary, notes, to-dos and recording) or chat.
        public func delete(_ item: SessionItem) async {
            if isOpen(item) { destination = .newChat }
            recents.remove { $0.id == item.id }
            do {
                switch item {
                case .meeting(let meeting): try await client.deleteMeeting(id: meeting.id)
                case .chat(let chat): try await client.deleteChat(id: chat.id)
                }
            } catch let error as ClientError {
                notice = error
                await reloadHistory()
            } catch {}
        }

        /// `chat` as a Recents item, once it is saved: its row, or for one not paged in yet, its id and title.
        public func session(of chat: ChatViewModel) -> SessionItem? {
            guard let id = chat.sessionId else { return nil }
            return history.first { $0.id == SessionItem.chatId(id) }
                ?? .chat(ChatSummary(id: id, title: chat.title, lastMessageAt: .now, messageCount: chat.turns.count))
        }

        public func isOpen(_ item: SessionItem) -> Bool {
            switch (item, destination) {
            case (.meeting(let meeting), .meeting(let id)): meeting.id == id
            case (.chat(let chat), .chat(let id)): chat.id == id
            default: false
            }
        }

        /// Recents' pages shown again.
        func reloadHistory() async {
            await recents.refresh()
        }

        // MARK: Events

        private func receive(_ event: AppEvent) async {
            await menuBar.receive(event)
            switch event {
            case .meetingUpdated, .chatSaved, .lagged:
                await reloadHistory()
            case .meetingDeleted(let id):
                if destination == .meeting(id: id) { destination = .newChat }
                recents.remove { $0.id == SessionItem.meetingId(id) }
            case .chatDeleted(let id):
                release { $0.key == .chat(id) || $0.chat?.sessionId == id }
                if destination == .chat(id: id) { destination = .newChat }
                if destination == .result(chatId: id) { closePage() }
                recents.remove { $0.id == SessionItem.chatId(id) }
            case .notificationAnswered(_, "open", let userInfo):
                // A notice Roci posted opens what it is about (`meeting:<id>`, `chat:<id>`, `dictation:<id>`,
                // `todo:<id>`, `result:<chat id>`).
                let target = userInfo["open"]?.split(separator: ":", maxSplits: 1).map(String.init) ?? []
                if target.count == 2 {
                    switch target[0] {
                    case "meeting": open(.meeting(id: target[1]))
                    case "chat": open(.chat(id: target[1]))
                    case "result": open(.result(chatId: target[1]))
                    case "dictation":
                        dictations.reveal(target[1])
                        open(.dictations)
                    case "todo": open(.agenda(.todos))
                    default: break
                    }
                }
            case .settingChanged(.hideToolCalls), .settingChanged(.onboarding):
                await readGeneral()
            case .meetingRecordRequested(let event, let join):
                await record(event, join: join)
            case .callRecordRequested(let title):
                if recorder.meetingId == nil { await startRecording(title: title) }
            case .recordingStarted, .recordingStopped, .recordingPauseChanged:
                recorder = (try? await client.getRecorderState()) ?? recorder
            case .activityChanged:
                await activity.reload()
            default:
                break
            }
        }

        private static func clock(of recorder: RecorderState) -> MeetingDock.Clock? {
            guard case .recording(_, let recorded, let paused, _) = recorder else { return nil }
            return MeetingDock.Clock(recorded: recorded, since: paused ? nil : .now)
        }

        static func defaultTitle(now: Date = Date()) -> String {
            "Recording " + now.formatted(date: .abbreviated, time: .shortened)
        }
    }
#endif
