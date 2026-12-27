#if os(iOS)
    import Client
    import Foundation
    import Observation
    import UI

    /// The iPhone app once paired: its chats, the screens open over them, and how the connection stands.
    @Observable @MainActor
    public final class PhoneViewModel {
        /// What opens over the list of chats.
        enum Screen: Hashable {
            case newChat
            case search
            case chat(id: String)
            case dictations
            case gallery
            case image(path: String)
            case settings
            case dictationSettings
            case artifact(path: String)
        }

        let appName: String
        public private(set) var computer: PairedComputer
        var path: [Screen] = []
        var deleting: SessionItem?
        var renaming: SessionItem?
        /// What the chat being renamed will be called.
        var newTitle = ""
        /// What went wrong, or where to go instead.
        var notice: String?
        private(set) var connection = ConnectionState.connecting
        private var network = NetworkAccess.local
        /// Why the Mac can't be used, once that has lasted a moment; nil while all is well.
        private(set) var problem: ConnectionProblem?
        /// The problem waiting out that moment.
        private var settling: Task<Void, Never>?
        private static let problemDelay = Duration.seconds(2)
        /// What makes the Mac work away from home.
        var showsAwaySetup = false
        /// The camera, for another Mac's code or this one's again.
        var showsPairing = false
        /// Where to, while it is asked whether what is unfinished here may be lost.
        var leavingFor: Next?
        /// Another Mac's turn has come: nothing of this one is told any more.
        private var hasLeft = false
        let dictations: DictationsViewModel
        let search: ChatSearchViewModel
        let speech: PhoneSpeechViewModel
        let artifact: ArtifactViewModel
        let gallery: GalleryViewModel
        /// Dictating into a chat and talking in one, as on the Mac.
        public let voice: VoiceViewModel
        /// The Mac's settings this iPhone shows: its vocabulary.
        let personalization: PersonalizationViewModel
        /// The speech model the Mac dictates with; nil until it has said, or while none is chosen.
        private(set) var computerSpeechModel: String?

        private let client: any BackendClient
        private let link: any ComputerLink
        /// Whether the Mac is reached away from home.
        let away: AwayViewModel
        private var isOnTailscale = false
        /// The Macs to switch between; nil in the sample, which has none.
        let computers: ComputersViewModel?
        /// Whether what is sent may reach the Mac's AI companies; nil where nothing leaves (sample data).
        let consent: AIConsent?
        /// Out of the sample the welcome page opened; nil in the app itself.
        let leaveSample: (() -> Void)?
        private let chats: PagedList<SessionItem, ItemCursor, Void>
        /// The chats opened, the last one first, so going back to one shows it at once.
        private var opened: [ChatViewModel] = []
        private var draft: ChatViewModel?
        /// The open chat's row, where the list hasn't come to it.
        private var unlisted: SessionItem?
        private static let openedLimit = 5

        public init(
            client: any BackendClient, computer: PairedComputer, appName: String, speech: PhoneSpeechViewModel,
            permissions: any PermissionServices, link: any ComputerLink, computers: ComputersViewModel? = nil,
            consent: AIConsent? = nil, leaveSample: (() -> Void)? = nil
        ) {
            self.client = client
            self.computer = computer
            self.appName = appName
            self.speech = speech
            self.link = link
            away = AwayViewModel(link: link)
            self.computers = computers
            self.consent = consent
            self.leaveSample = leaveSample
            dictations = DictationsViewModel(client: client)
            search = ChatSearchViewModel(client: client)
            artifact = ArtifactViewModel(client: client)
            gallery = GalleryViewModel(client: client)
            voice = VoiceViewModel(client: client, system: permissions)
            personalization = PersonalizationViewModel(client: client)
            chats = PagedList(failure: String(localized: "Chats couldn’t load")) { after, limit in
                let items = try await client.listItems(before: after, limit: limit, filter: ItemFilter(kind: .chat))
                return .resuming(items, limit: limit, cursor: \.cursor)
            }
            voice.isReadyToDictate = speech.isReadyToDictate
            voice.maySend = maySend
            voice.keepRunning = { [system = speech.system] in $0 ? system.beginWork() : system.endWork() }
        }

        private var maySend: @MainActor () -> Bool { { [consent] in consent?.maySend() ?? true } }
        var days: [DayGroup<SessionItem>] { DayGroup.group(chats.items, by: \.at) }
        var phase: ListPhase { chats.phase() }
        var paging: Paging { chats.paging() }
        /// What is on the Mac can be changed now: a question sent, a chat renamed, a row deleted.
        var canChange: Bool { problem == nil }
        /// A try at the Mac is under way while its notice shows.
        var isTryingAgain: Bool { problem == .unreachable && connection == .connecting }

        /// Follows the connection and the computer's events while the app shows.
        func follow() async {
            let changes = client.changes { event in
                switch event {
                case .lagged, .chatSaved, .chatDeleted: true
                default: false
                }
            }
            let providerChanges = client.changes { event in
                switch event {
                case .lagged, .providersChanged: true
                default: false
                }
            }
            let speechChanges = client.changes { event in
                switch event {
                case .lagged, .settingChanged(.personalization), .settingChanged(.transcriptionModel),
                    .settingChanged(.transcriptionProvider):
                    true
                default: false
                }
            }
            await withDiscardingTaskGroup { group in
                group.addTask { await self.followConnection() }
                group.addTask {
                    await self.readComputerSpeech()
                    for await _ in speechChanges { await self.readComputerSpeech() }
                }
                if let consent = self.consent {
                    group.addTask {
                        await consent.refresh(from: self.client)
                        for await _ in providerChanges { await consent.refresh(from: self.client) }
                    }
                }
                group.addTask {
                    await self.chats.refresh()
                    for await _ in changes { await self.refreshShown() }
                }
            }
        }

        /// The Mac's vocabulary, which the keyboard spells by too, and its speech model.
        private func readComputerSpeech() async {
            // Sample words are nobody's.
            if await personalization.refresh(), leaveSample == nil, !hasLeft {
                speech.tellKeyboard(personalization.settings.vocabulary)
            }
            guard let chosen = try? await client.getDefaultModels().transcription else { return }
            let offered = try? await client.listModelChoices(.transcribe).groups.flatMap(\.choices)
            let choice = offered?.first { $0.provider == chosen.provider && $0.modelId == chosen.model }
            computerSpeechModel = choice?.label ?? chosen.model
        }

        private func refreshShown() async {
            await chats.refresh()
            if path.contains(.search) { await search.refresh() }
        }

        private func followConnection() async {
            for await state in link.connectionStates() {
                connection = state
                review()
            }
        }

        /// The iPhone's network and whether its Tailscale is on, now and as they change.
        public func follow(_ network: NetworkAccess, isOnTailscale: Bool) {
            (self.network, self.isOnTailscale) = (network, isOnTailscale)
            review()
            away.retry()
        }

        /// What the Mac last said of itself.
        public func follow(_ computer: PairedComputer) {
            self.computer = computer
            review()
        }

        /// Shows the problem once one has lasted a moment, then follows it; gone at once, but kept while another try
        /// is under way.
        private func review() {
            let isConnected = connection == .connected
            away.follow(
                .init(
                    isOnComputer: computer.worksAway, isOnPhone: isOnTailscale, isConnected: isConnected,
                    isInUse: isConnected && link.isConnectedAway()))
            guard problem == nil else {
                if found == nil, isTryingAgain { return }
                return problem = found
            }
            guard found != nil else {
                settling?.cancel()
                return settling = nil
            }
            guard settling == nil else { return }
            settling = Task { [weak self] in
                try? await Task.sleep(for: Self.problemDelay)
                guard !Task.isCancelled, let self else { return }
                (problem, settling) = (found, nil)
            }
        }

        /// The problem as things stand now.
        private var found: ConnectionProblem? {
            ConnectionProblem(connection, network: network, worksAway: away.mayWork)
        }

        /// Does what a problem's button says.
        func apply(_ remedy: ConnectionProblem.Remedy) {
            switch remedy {
            case .tryAgain: checkConnection()
            case .showAwaySetup: showsAwaySetup = true
            case .pairAgain: showsPairing = true
            }
        }

        // MARK: Another Mac

        /// What the open Mac is left for.
        enum Next: Hashable {
            case computer(PairedComputer)
            case pairing
        }

        /// Goes to `next`, once what is unfinished here may be lost.
        func leave(for next: Next) {
            if hasUnfinished { leavingFor = next } else { go(to: next) }
        }

        func go(to next: Next) {
            switch next {
            case .computer(let computer): computers?.onOpen(computer)
            case .pairing: showsPairing = true
            }
        }

        /// Something is typed and not sent, or a reply is still coming.
        private var hasUnfinished: Bool {
            (opened + [draft].compactMap(\.self)).contains {
                $0.isStreaming || !$0.draft.isEmpty || !$0.attachments.isEmpty
            }
        }

        /// The end of this Mac's turn: what listens ends with it.
        public func endTurn() {
            hasLeft = true
            away.stop()
            voice.stopListening()
        }

        /// Says why another Mac wasn't opened; the camera's sheet says it by itself.
        public func tell(_ failure: String) {
            if !showsPairing { notice = failure }
        }

        /// Opens where the Mac was switched from: Settings, or its chats.
        public func open(after before: PhoneViewModel?) {
            if before?.path.last == .settings { path = [.settings] }
        }

        /// Reads `chat` once the Mac is back.
        func reopen(_ chat: ChatViewModel) async {
            guard connection == .connected, let id = chat.sessionId else { return }
            await chat.load(id)
        }

        func refresh() async {
            if problem != nil { checkConnection() }
            await chats.refresh()
        }

        /// Checks the connection now; its state follows through `connection`.
        func checkConnection() { link.wake() }

        /// Does `change`, or says why the computer can't be told of it now.
        func changeOnComputer(_ change: () -> Void) {
            guard let problem else { return change() }
            notice = problem.title(appName: appName, computer: computer.name)
        }

        func askToRename(_ item: SessionItem) {
            changeOnComputer { (newTitle, renaming) = (item.title, item) }
        }

        func askToDelete(_ item: SessionItem) {
            changeOnComputer { deleting = item }
        }

        /// The row of the chat with `id`, once it is saved: as listed, or as `findRow` read it.
        func item(ofChat id: String?) -> SessionItem? {
            let isIt = { (item: SessionItem) in if case .chat(let chat) = item { chat.id == id } else { false } }
            return chats.items.first(where: isIt) ?? unlisted.flatMap { isIt($0) ? $0 : nil }
        }

        /// Reads the row of an open chat further back than the list has come: search and links open those too.
        func findRow(ofChat id: String?) async {
            guard let id, item(ofChat: id) == nil else { return }
            unlisted = try? await client.getItems(kind: .chat, ids: [id]).first
        }

        func openSearch() {
            search.query = ""
            path.append(.search)
        }

        /// Copies a kept file here from the Mac, unless it is here already.
        var bringFile: @Sendable (URL) async -> Void { { [client] in await client.bringFile($0) } }

        /// Says that a page or setting is on the computer.
        func pointToComputer() { notice = PhoneCopy.onTheMac(appName: appName, computer: computer.name) }

        /// The chat on `screen`: the same instance while it is kept.
        func chat(for screen: Screen) -> ChatViewModel {
            if case .chat(let id) = screen {
                if let model = opened.first(where: { $0.sessionId == id }) { return model }
                let model = makeChat(id)
                keep(model)
                return model
            }
            if let draft { return draft }
            let model = makeChat(nil)
            draft = model
            return model
        }

        private func makeChat(_ id: String?) -> ChatViewModel {
            let chat = ChatViewModel(client: client, sessionId: id) { [weak self] in self?.canChange == true }
            chat.maySend = maySend
            return chat
        }

        /// Opens a page a chat links to; one this app doesn't have says where it is.
        func open(_ destination: Destination) {
            switch destination {
            case .newChat: startChat()
            case .chat(let id), .result(let id): path.append(.chat(id: id))
            case .dictations: path.append(.dictations)
            case .library: path.append(.gallery)
            case .image(let image): path.append(.image(path: image))
            case .artifact(let artifact): path.append(.artifact(path: artifact))
            default: pointToComputer()
            }
        }

        func startChat() {
            // A new chat that was sent is a saved one now; an unsent one keeps its words.
            if let sent = draft, sent.sessionId != nil {
                keep(sent)
                draft = nil
            }
            path = [.newChat]
        }

        private func keep(_ model: ChatViewModel) {
            opened.insert(model, at: .zero)
            while opened.count > Self.openedLimit, let index = opened.lastIndex(where: { !$0.isStreaming }),
                index > .zero
            {
                opened.remove(at: index).stop()
            }
        }

        func delete(_ item: SessionItem) async {
            guard case .chat(let chat) = item else { return }
            await run {
                try await client.deleteChat(id: chat.id)
                chats.remove { $0.id == item.id }
                path.removeAll { $0 == .chat(id: chat.id) || $0 == .newChat && draft?.sessionId == chat.id }
            }
        }

        func rename(_ item: SessionItem, to title: String) async {
            let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
            guard case .chat(let chat) = item, !title.isEmpty else { return }
            await run {
                try await client.renameChat(id: chat.id, title: title)
                chats.update(item.id) { $0 = $0.renamed(title) }
                if unlisted?.id == item.id { unlisted = item.renamed(title) }
            }
        }

        private func run(_ work: () async throws -> Void) async {
            do {
                try await work()
            } catch let error as ClientError {
                notice = error.text
            } catch {
                notice = error.localizedDescription
            }
        }
    }
#endif
