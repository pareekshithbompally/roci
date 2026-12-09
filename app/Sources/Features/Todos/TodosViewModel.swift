import Client
import Foundation
import Observation
import UI

/// To-dos (P374–P394, docs/plans/todos.md): Rust's sections, search and filter; edits show at once, roll back on failure.
@Observable @MainActor
public final class TodosViewModel {
    /// A section's rows, in Rust's order.
    public struct Group: Identifiable, Sendable {
        public let section: TodoSection
        public let items: [TodoItem]
        public var id: TodoSection { section }
    }

    /// How many to-dos one page asks for.
    static let pageSize = 100
    /// Meetings the form's picker offers, newest first.
    static let meetingChoices = 30

    private let client: any BackendClient
    /// The one meeting this list shows (a meeting page's To-dos); nil shows every to-do.
    let meetingId: String?
    public private(set) var items: [TodoItem] = []
    public private(set) var total = 0
    public private(set) var openCount = 0
    public private(set) var doneCount = 0
    public var query = "" {
        didSet { if query != oldValue { scheduleReload() } }
    }
    public var show = TodoShow.all {
        didSet { if show != oldValue { Task { await reload() } } }
    }
    public private(set) var selectedId: String?
    public private(set) var openId: String?
    private var hasLoaded = false
    private var isLoading = true
    private var isLoadingMore = false
    private var loadFailure: String?
    /// The last failed action, over the list.
    public var failure: String?
    /// Asked before it's deleted.
    public var deleting: TodoItem?
    /// The ＋ form's fields; kept while the panel closes, so the form never reads a draft that's gone.
    public var draft = TodoDraft()
    private var formOpen = false
    public private(set) var isSaving = false
    /// Called when the to-do form opens (New To-do or a row's Edit), so a page can close its other panel.
    public var onFormOpen: (() -> Void)?
    /// The meetings the form can file a to-do under (id, title).
    public private(set) var meetings: [(id: String, title: String)] = []
    private var generation = 0
    private var pending: Task<Void, Never>?
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient, meetingId: String? = nil) {
        self.client = client
        self.meetingId = meetingId
    }

    public var groups: [Group] {
        var groups: [Group] = []
        for item in items {
            if let last = groups.last, last.section == item.section {
                groups[groups.count - 1] = Group(section: last.section, items: last.items + [item])
            } else {
                groups.append(Group(section: item.section, items: [item]))
            }
        }
        return groups
    }

    public var phase: ListPhase {
        if let loadFailure { return .failed(loadFailure) }
        if !hasLoaded { return .firstLoad }
        if isLoadingMore { return .loadingMore }
        if items.isEmpty { return openCount + doneCount == 0 && query.isEmpty ? .empty : .noMatch }
        return isLoading ? .refreshing : .loaded
    }

    public var hasMore: Bool { items.count < total }

    /// The ＋ panel is open (a binding for `floatingPanel`); opening it from the button starts a new to-do.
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
                case .todosChanged, .lagged: await self?.reload()
                default: break
                }
            }
        }
    }

    /// The first pages again, as many rows as are shown.
    func reload() async {
        await fetch(offset: 0, limit: max(Self.pageSize, items.count))
    }

    public func loadMore() async {
        guard hasMore, !isLoading else { return }
        await fetch(offset: items.count, limit: Self.pageSize)
    }

    private func fetch(offset: Int, limit: Int) async {
        generation += 1
        let current = generation
        isLoading = true
        isLoadingMore = offset > 0
        do {
            let page = try await client.listTodos(
                query: query, show: show, meetingId: meetingId, limit: limit, offset: offset)
            guard current == generation else { return }
            items = offset == 0 ? page.items : items + page.items
            total = page.total
            openCount = page.open
            doneCount = page.done
            loadFailure = nil
        } catch {
            guard current == generation else { return }
            loadFailure = TodosCopy.loadFailed
        }
        hasLoaded = true
        isLoading = false
        isLoadingMore = false
    }

    private func scheduleReload() {
        pending?.cancel()
        pending = Task { [weak self] in
            try? await Task.sleep(for: Motion.searchDebounce)
            guard !Task.isCancelled else { return }
            await self?.reload()
        }
    }

    // MARK: Rows

    /// A click: selects `id` and opens it, or closes it when it's open.
    public func toggle(_ id: String) {
        selectedId = id
        openId = openId == id ? nil : id
    }

    public func toggleSelected() {
        if let selectedId { toggle(selectedId) }
    }

    /// Selects the next (`step` 1) or previous (-1) row, or the first; an open row moves with it.
    public func move(_ step: Int) {
        let ids = items.map(\.id)
        guard !ids.isEmpty else { return }
        let next = selectedId.flatMap { ids.firstIndex(of: $0) }.map { ids[min(max($0 + step, 0), ids.count - 1)] }
        let wasOpen = openId != nil
        selectedId = next ?? ids.first
        if wasOpen { openId = selectedId }
    }

    public var selected: TodoItem? { items.first { $0.id == selectedId } }

    /// Ticks a to-do done or open again at once; Rust's reload puts it in its section, a failure puts it back.
    public func setDone(_ item: TodoItem, _ done: Bool) async {
        replace(item.id) {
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

    /// Deletes the to-do asked about at once; a failure brings the list back, with a note.
    public func confirmDelete() async {
        guard let item = deleting else { return }
        deleting = nil
        items.removeAll { $0.id == item.id }
        if openId == item.id { openId = nil }
        if selectedId == item.id { selectedId = nil }
        do {
            try await client.deleteTodo(id: item.id)
        } catch {
            failure = TodosCopy.deleteFailed
            await reload()
        }
    }

    private func replace(_ id: String, _ change: (inout TodoItem) -> Void) {
        guard let index = items.firstIndex(where: { $0.id == id }) else { return }
        change(&items[index])
    }

    // MARK: The form

    /// Opens the ＋ form on a new to-do (filed under `meetingId` when given).
    public func startNew(meetingId: String? = nil) {
        draft = TodoDraft(meetingId: meetingId ?? self.meetingId)
        formOpen = true
        onFormOpen?()
        Task { await loadMeetings() }
    }

    /// Opens the ＋ form on `item`.
    public func startEdit(_ item: TodoItem) {
        draft = TodoDraft(item)
        formOpen = true
        onFormOpen?()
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
