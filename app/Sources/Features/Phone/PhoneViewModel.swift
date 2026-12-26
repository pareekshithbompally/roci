#if os(iOS)
    import Client
    import Observation
    import UI

    /// The iPhone app once paired: its chats, the screens open over them, and how the connection stands.
    @Observable @MainActor
    public final class PhoneViewModel {
        /// What opens over the list of chats.
        enum Screen: Hashable {
            case newChat
            case chat(id: String)
            case dictations
            case settings
            case artifact(path: String)
        }

        let appName: String
        let computer: PairedComputer
        var path: [Screen] = []
        var deleting: SessionItem?
        var renaming: SessionItem?
        /// What went wrong, or where to go instead.
        var notice: String?
        private(set) var connection = ConnectionState.connecting
        let dictations: DictationsViewModel
        let artifact: ArtifactViewModel

        private let client: any BackendClient
        private let connectionStates: () -> AsyncStream<ConnectionState>
        private let reconnect: () -> Void
        private let chats: PagedList<SessionItem, ItemCursor, Void>
        /// The chats opened, the last one first, so going back to one shows it at once.
        private var opened: [ChatViewModel] = []
        private var draft: ChatViewModel?
        private static let openedLimit = 5

        public init(
            client: any BackendClient, computer: PairedComputer, appName: String,
            connectionStates: @escaping () -> AsyncStream<ConnectionState>, reconnect: @escaping () -> Void
        ) {
            self.client = client
            self.computer = computer
            self.appName = appName
            self.connectionStates = connectionStates
            self.reconnect = reconnect
            dictations = DictationsViewModel(client: client)
            artifact = ArtifactViewModel(client: client)
            chats = PagedList(failure: String(localized: "Chats couldn’t load")) { after, limit in
                let items = try await client.listItems(before: after, limit: limit, filter: ItemFilter(kind: .chat))
                return .resuming(items, limit: limit, cursor: \.cursor)
            }
        }

        var days: [DayGroup<SessionItem>] { DayGroup.group(chats.items, by: \.at) }
        var phase: ListPhase { chats.phase() }
        var paging: Paging { chats.paging() }
        var problem: String? { PhoneCopy.problem(connection, computer: computer.name) }

        /// Follows the connection and the computer's events while the app shows.
        func follow() async {
            let changes = client.changes { event in
                switch event {
                case .lagged, .chatSaved, .chatDeleted: true
                default: false
                }
            }
            await withDiscardingTaskGroup { group in
                group.addTask { await self.followConnection() }
                group.addTask {
                    await self.chats.refresh()
                    for await _ in changes { await self.chats.refresh() }
                }
            }
        }

        private func followConnection() async {
            for await state in connectionStates() { connection = state }
        }

        func refresh() async { await chats.refresh() }

        /// Checks the connection now; its state follows through `connection`.
        func checkConnection() { reconnect() }

        /// Says that a page or setting is on the computer.
        func pointToComputer() { notice = PhoneCopy.onTheMac(appName: appName, computer: computer.name) }

        /// The chat on `screen`: the same instance while it is kept.
        func chat(for screen: Screen) -> ChatViewModel {
            if case .chat(let id) = screen {
                if let model = opened.first(where: { $0.sessionId == id }) { return model }
                let model = ChatViewModel(client: client, sessionId: id)
                keep(model)
                return model
            }
            if let draft { return draft }
            let model = ChatViewModel(client: client)
            draft = model
            return model
        }

        /// Opens a page a chat links to; one this app doesn't have says where it is.
        func open(_ destination: Destination) {
            switch destination {
            case .newChat: startChat()
            case .chat(let id), .result(let id): path.append(.chat(id: id))
            case .dictations: path.append(.dictations)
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
            }
        }

        func rename(_ item: SessionItem, to title: String) async {
            let title = title.trimmingCharacters(in: .whitespacesAndNewlines)
            guard case .chat(let chat) = item, !title.isEmpty else { return }
            await run {
                try await client.renameChat(id: chat.id, title: title)
                chats.update(item.id) { $0 = $0.renamed(title) }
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
