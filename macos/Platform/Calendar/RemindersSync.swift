import Client
import EventKit
import Foundation

/// Two-way to-do ↔ Reminders sync while the integration is on: to-dos go to the chosen list, tagged with a
/// `<scheme>://todo/<id>` link; completion made in Reminders comes back. A to-do's reminder is created once: one the
/// user deleted in Reminders isn't re-created on a later edit.
actor RemindersSync {
    struct ListChoice: Sendable, Hashable, Identifiable {
        let id: String
        let title: String
    }

    private let client: any BackendClient
    private let eventKit: EventKitStore
    private let tagPrefix: String
    private let appName: String
    /// To-dos that have had a reminder, kept between runs.
    private var sent: Set<String>
    private static let sentKey = "remindersSentTodoIds"

    init(client: any BackendClient, eventKit: EventKitStore, scheme: String, appName: String) {
        self.client = client
        self.eventKit = eventKit
        tagPrefix = scheme + "://todo/"
        self.appName = appName
        sent = Set(UserDefaults.standard.stringArray(forKey: Self.sentKey) ?? [])
    }

    /// The Reminders lists to choose from.
    func lists() -> [ListChoice] {
        eventKit.sync { store in
            store.calendars(for: .reminder).map { ListChoice(id: $0.calendarIdentifier, title: $0.title) }
        }
    }

    /// The list titled `title`, created in the default Reminders account when missing.
    func ensureList(titled title: String) throws -> String {
        try eventKit.sync { store in
            if let existing = store.calendars(for: .reminder).first(where: { $0.title == title }) {
                return existing.calendarIdentifier
            }
            guard let source = store.defaultCalendarForNewReminders()?.source else {
                throw PlatformFailure.unavailable("No Reminders account on this Mac")
            }
            let list = EKCalendar(for: .reminder, eventStore: store)
            list.title = title
            list.source = source
            try store.saveCalendar(list, commit: true)
            return list.calendarIdentifier
        }
    }

    /// Sends every to-do to the list: creates reminders for to-dos never sent, updates the rest, and deletes the
    /// reminders of to-dos that are gone. Then pulls completion back.
    func reconcile() async {
        guard let listId = await readyList(), let todos = await allTodos() else { return }
        await pull(listId: listId, todos: todos)
        let ids = Set(todos.map(\.id))
        eventKit.sync { store in
            guard let list = store.calendar(withIdentifier: listId) else { return }
            var tagged = tagged(in: list, store: store)
            for todo in todos {
                let existing = tagged.removeValue(forKey: todo.id)
                guard existing != nil || (!sent.contains(todo.id) && !todo.completed) else { continue }
                let reminder = existing ?? EKReminder(eventStore: store)
                reminder.calendar = list
                reminder.title = todo.text
                reminder.notes = todo.meetingTitle.map { "From “\($0)” in \(appName)" }
                reminder.url = URL(string: tagPrefix + todo.id)
                reminder.dueDateComponents = todo.dueDate.flatMap(Self.day)
                reminder.isCompleted = todo.completed
                try? store.save(reminder, commit: false)
                sent.insert(todo.id)
            }
            for (todoId, reminder) in tagged where !ids.contains(todoId) {
                try? store.remove(reminder, commit: false)
            }
            try? store.commit()
        }
        UserDefaults.standard.set(Array(sent), forKey: Self.sentKey)
    }

    /// Completion changed in Reminders → the matching to-dos.
    func pull() async {
        guard let listId = await readyList(), let todos = await allTodos() else { return }
        await pull(listId: listId, todos: todos)
    }

    private func pull(listId: String, todos: [TodoItem]) async {
        let states = eventKit.sync { store -> [String: Bool] in
            guard let list = store.calendar(withIdentifier: listId) else { return [:] }
            return tagged(in: list, store: store).mapValues(\.isCompleted)
        }
        for todo in todos {
            if let completed = states[todo.id], completed != todo.completed {
                try? await client.setTodoCompleted(id: todo.id, completed: completed)
            }
        }
    }

    /// The list to sync with, or nil when the integration is off or access is gone.
    private func readyList() async -> String? {
        guard let setting = try? await client.readSetting(.remindersIntegration, as: IntegrationSetting.self),
            setting.enabled, let listId = setting.listId, eventKit.access(to: .reminder) == .authorized
        else { return nil }
        return listId
    }

    private func allTodos() async -> [TodoItem]? {
        var items: [TodoItem] = []
        while true {
            guard let page = try? await client.listTodos(completed: nil, limit: 500, offset: items.count) else {
                return nil
            }
            items += page.items
            if page.items.isEmpty || items.count >= page.total { return items }
        }
    }

    /// The tagged reminders in `list`, by to-do id. Runs on the store's queue.
    private nonisolated func tagged(in list: EKCalendar, store: EKEventStore) -> [String: EKReminder] {
        let found = Mutexed<[EKReminder]>([])
        let done = DispatchSemaphore(value: 0)
        store.fetchReminders(matching: store.predicateForReminders(in: [list])) { reminders in
            found.value = reminders ?? []
            done.signal()
        }
        done.wait()
        var byTodo: [String: EKReminder] = [:]
        for reminder in found.value {
            guard let url = reminder.url?.absoluteString, url.hasPrefix(tagPrefix) else { continue }
            byTodo[String(url.dropFirst(tagPrefix.count))] = reminder
        }
        return byTodo
    }

    /// "YYYY-MM-DD…" → an all-day due date.
    private static func day(_ text: String) -> DateComponents? {
        let parts = text.prefix(10).split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return nil }
        return DateComponents(year: parts[0], month: parts[1], day: parts[2])
    }
}

/// A value handed across EventKit's completion handler.
private final class Mutexed<Value>: @unchecked Sendable {
    var value: Value

    init(_ value: Value) {
        self.value = value
    }
}
