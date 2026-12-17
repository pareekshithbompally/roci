import Client
import Foundation
import Observation
import UI

/// To-dos (P374–P394, docs/plans/todos.md): Rust's sections, search and filter; edits show at once, roll back on failure.
@Observable @MainActor
public final class TodosViewModel {
    /// Where its list was left.
    let place = PagePlace()
    /// A section's rows, in Rust's order.
    public struct Group: Identifiable, Sendable {
        public let section: TodoSection
        public let items: [TodoItem]
        public var id: TodoSection { section }
    }

    /// How many to-dos the search and filter find (`total`), and how many are open and done whatever they are.
    public struct Counts: Sendable {
        public let total: Int
        public let open: Int
        public let done: Int
    }

    typealias Rows = PagedList<TodoItem, Int, Counts>

    /// Meetings the form's picker offers, newest first.
    static let meetingChoices = 30

    private let client: any BackendClient
    /// The one meeting this list shows (a meeting page's To-dos); nil shows every to-do.
    let meetingId: String?
    /// The to-dos the search and filter find, in Rust's order, a page at a time.
    private let list: Rows
    public var query = "" {
        didSet { if query != oldValue { scheduleReload() } }
    }
    public var show = TodoShow.all {
        didSet { if show != oldValue { Task { await reopen() } } }
    }
    /// The row the keys act on, and the one whose details show.
    public private(set) var selection = ListSelection()
    /// Whose the to-do with its details open is, when Roci knows them.
    private var detailsOwner: (todoId: String, owner: Entity)?
    /// The last failed action, over the list.
    public var failure: String?
    /// Asked before it's deleted.
    public var deleting: TodoItem?
    /// The ＋ form's fields; kept while the panel closes, so the form never reads a draft that's gone.
    public var draft = TodoDraft()
    private var formOpen = false
    public private(set) var isSaving = false
    /// The meetings the form can file a to-do under (id, title).
    public private(set) var meetings: [(id: String, title: String)] = []
    private var pending: Task<Void, Never>?
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient, meetingId: String? = nil) {
        self.client = client
        self.meetingId = meetingId
        list = Rows(
            failure: TodosCopy.loadFailed, fetch: Self.pages(client, query: "", show: .all, meetingId: meetingId))
    }

    /// Pages of the to-dos matching `query` and `show`, by offset; each brings the open and done counts.
    private static func pages(_ client: any BackendClient, query: String, show: TodoShow, meetingId: String?)
        -> Rows.Fetch
    {
        { after, limit in
            let offset = after ?? 0
            let page = try await client.listTodos(
                query: query, show: show, meetingId: meetingId, limit: limit, offset: offset)
            let end = offset + page.items.count
            return .init(
                items: page.items, next: end < page.total ? end : nil,
                summary: Counts(total: page.total, open: page.open, done: page.done))
        }
    }

    public var items: [TodoItem] { list.items }
    public var total: Int { list.summary?.total ?? 0 }
    public var openCount: Int { list.summary?.open ?? 0 }
    public var doneCount: Int { list.summary?.done ?? 0 }

    /// Stops following the backend's changes (its meeting page released).
    func stop() {
        listening?.cancel()
        listening = nil
    }

    /// Memory pressure: the list cut back to its first page.
    func trimToFirstPage() {
        list.trimToFirstPage()
    }

    /// The rows under their sections, in Rust's section order.
    public var groups: [Group] {
        let bySection = Dictionary(grouping: items, by: \.section)
        return TodoSection.allCases.compactMap { section in
            bySection[section].map { Group(section: section, items: $0) }
        }
    }

    /// Finding nothing reads as no match once a to-do exists or a search is on.
    public var phase: ListPhase { list.phase(matching: openCount + doneCount > 0 || !query.isEmpty) }
    public var paging: Paging { list.paging(matching: openCount + doneCount > 0 || !query.isEmpty) }

    /// The form is open in the side pane (`formPane`); opening it from ＋ starts a new to-do.
    public var isFormOpen: Bool {
        get { formOpen }
        set {
            if newValue { startNew() } else { formOpen = false }
        }
    }

    /// Loads the first page, then follows every to-do change (any source: chat, a summary, Reminders).
    public func load() async {
        await reload()
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .todosChanged(let ids): await self?.changed(ids)
                case .lagged: await self?.reload()
                default: break
                }
            }
        }
    }

    /// The first page again, the rows after it kept.
    func reload() async {
        await list.refresh()
    }

    public func loadMore() async {
        await list.loadMore()
    }

    /// The list for the search and filter as they are now.
    private func reopen() async {
        await list.load(Self.pages(client, query: query, show: show, meetingId: meetingId))
    }

    /// To-dos changed: the first page again, and the changed rows further down read in place (gone ones dropped).
    private func changed(_ ids: [String]) async {
        await reload()
        let first = Set(items.prefix(Paging.pageSize).map(\.id))
        let later = ids.filter { id in !first.contains(id) && items.contains { $0.id == id } }
        guard !later.isEmpty, let read = try? await client.getTodos(ids: later) else { return }
        let fresh = Dictionary(read.map { ($0.id, $0) }, uniquingKeysWith: { a, _ in a })
        list.remove { later.contains($0.id) && fresh[$0.id] == nil }
        for item in read { list.update(item.id) { $0 = item } }
    }

    private func scheduleReload() {
        pending?.cancel()
        pending = Task { [weak self] in
            try? await Task.sleep(for: Motion.searchDebounce)
            guard !Task.isCancelled else { return }
            await self?.reopen()
        }
    }

    // MARK: Rows

    public func select(_ id: String) { selection.select(id) }
    public func toggleDetails(_ id: String) {
        selection.toggleDetails(id)
        Task { await findOwner() }
    }
    public func toggleSelectedDetails() {
        if let id = selection.selectedId { toggleDetails(id) }
    }
    public func closeDetails() { selection.closeDetails() }

    /// Whose `item` is, once its details are open.
    func owner(of item: TodoItem) -> Entity? {
        detailsOwner?.todoId == item.id ? detailsOwner?.owner : nil
    }

    private func findOwner() async {
        guard let id = selection.detailsId else { return }
        let owner = try? await client.getTodoOwner(id: id)
        guard selection.detailsId == id else { return }
        detailsOwner = owner.map { (id, $0) }
    }

    /// ↑↓ over the rows shown.
    public func move(_ step: Int) {
        selection.move(step, in: items.map(\.id))
    }

    public var selected: TodoItem? { items.first { $0.id == selection.selectedId } }

    /// Ticks a to-do done or open again at once; Rust's reload puts it in its section, a failure puts it back.
    public func setDone(_ item: TodoItem, _ done: Bool) async {
        list.update(item.id) {
            $0.completed = done
            if done { $0.reminder = nil }
        }
        do {
            try await client.setTodoCompleted(id: item.id, completed: done)
        } catch {
            failure = TodosCopy.saveFailed
            await reload()
        }
    }

    /// Reminds of a to-do at `at`; nil takes its reminder away.
    public func remind(_ item: TodoItem, at: Date?) async {
        do {
            if let at {
                try await client.scheduleTodoReminder(todoId: item.id, fireAt: at)
            } else {
                try await client.removeTodoReminder(todoId: item.id)
            }
        } catch {
            failure = TodosCopy.reminderFailed
        }
    }

    /// The Remind me menu's times for `item`: in 1 and 3 hours, tomorrow at 9:00, and its due date when ahead.
    public func reminderChoices(for item: TodoItem, now: Date = Date()) -> [(title: String, at: Date)] {
        let calendar = Calendar.current
        var choices: [(String, Date)] = [
            (TodosCopy.inOneHour, now.addingTimeInterval(3600)),
            (TodosCopy.inThreeHours, now.addingTimeInterval(3 * 3600)),
        ]
        if let tomorrow = calendar.date(byAdding: .day, value: 1, to: now),
            let morning = calendar.date(bySettingHour: 9, minute: 0, second: 0, of: tomorrow)
        {
            choices.append((TodosCopy.tomorrowMorning, morning))
        }
        if let due = item.due, let day = due.date {
            let at = due.time == nil ? calendar.date(bySettingHour: 9, minute: 0, second: 0, of: day) ?? day : day
            if at > now { choices.append((TodosCopy.onDueDate(at), at)) }
        }
        return choices
    }

    /// Deletes `item` at once; a failure brings the list back, with a note.
    public func delete(_ item: TodoItem) async {
        deleting = nil
        list.remove { $0.id == item.id }
        selection.forget(item.id)
        do {
            try await client.deleteTodo(id: item.id)
        } catch {
            failure = TodosCopy.deleteFailed
            await reload()
        }
    }

    // MARK: The form

    /// Opens the ＋ form on a new to-do (filed under `meetingId` when given).
    public func startNew(meetingId: String? = nil) {
        draft = TodoDraft(meetingId: meetingId ?? self.meetingId)
        formOpen = true
        Task { await loadMeetings() }
    }

    /// Opens the ＋ form on `item`.
    public func startEdit(_ item: TodoItem) {
        // The form takes over from the details: they close as it opens.
        selection.closeDetails()
        draft = TodoDraft(item)
        formOpen = true
        Task { await loadMeetings() }
    }

    /// Saves the draft; the form closes once it's saved, or stays with a note.
    public func saveDraft() async {
        guard formOpen, draft.canSave, !isSaving else { return }
        isSaving = true
        defer { isSaving = false }
        do {
            try await client.saveTodo(draft.input(newId: UUID().uuidString))
            formOpen = false
        } catch {
            failure = TodosCopy.saveFailed
        }
    }

    private func loadMeetings() async {
        let found = try? await client.listItems(
            before: nil, limit: Self.meetingChoices, filter: ItemFilter(kind: .meeting))
        meetings = (found ?? []).compactMap {
            guard case .meeting(let meeting) = $0 else { return nil }
            return (meeting.id, meeting.title)
        }
    }
}
