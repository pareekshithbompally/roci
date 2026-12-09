import Client
import EventKit
import Foundation

/// The Reminders side of the two-way to-do ↔ Reminders sync (ADR 0011): Rust decides; this reads the list and applies.
actor RemindersSync {
    struct ListChoice: Sendable, Hashable, Identifiable {
        let id: String
        let title: String
    }

    private let client: any BackendClient
    private let eventKit: EventKitStore
    private let scheme: String
    private let appName: String
    /// The last sync started; the next waits for it.
    private var running: Task<Void, Never>?
    /// Where the app kept the sent to-dos before Rust did; handed to Rust once, then removed.
    private static let oldSentKey = "remindersSentTodoIds"

    init(client: any BackendClient, eventKit: EventKitStore, scheme: String, appName: String) {
        self.client = client
        self.eventKit = eventKit
        self.scheme = scheme
        self.appName = appName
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

    /// Brings the list in line with the to-dos (and completion back from it).
    func reconcile() async {
        await sync(pullOnly: false)
    }

    /// What changed in Reminders (title, due, done) → the matching to-dos.
    func pull() async {
        await sync(pullOnly: true)
    }

    /// Runs one sync after the one before it ends, so two never read the list at once (and plan one reminder twice).
    private func sync(pullOnly: Bool) async {
        let previous = running
        let next = Task {
            await previous?.value
            await runSync(pullOnly: pullOnly)
        }
        running = next
        await next.value
    }

    private func runSync(pullOnly: Bool) async {
        guard eventKit.access(to: .reminder) == .authorized,
            let listId = try? await client.getIntegration(.reminders).listId
        else { return }
        await handOverOldState()
        let found = eventKit.sync { store in
            store.calendar(withIdentifier: listId).map { reminders(in: $0, store: store) } ?? []
        }
        let states = found.map { reminder in
            FoundReminder(
                reminderId: reminder.calendarItemIdentifier, url: reminder.url?.absoluteString,
                title: reminder.title ?? "",
                due: reminder.dueDateComponents.flatMap(Self.due),
                completed: reminder.isCompleted)
        }
        guard let plan = try? await client.syncReminders(found: states, scheme: scheme, pullOnly: pullOnly),
            !plan.writes.isEmpty || !plan.deletes.isEmpty
        else { return }
        let saved = apply(plan, found: found)
        // Only what was saved counts as synced: a failed save is offered again next time.
        if !saved.isEmpty { try? await client.confirmRemindersWritten(saved) }
    }

    /// Writes and deletes the plan's reminders in one commit; the writes that were saved.
    private func apply(_ plan: RemindersPlan, found: [EKReminder]) -> [ReminderWrite] {
        let byId = Dictionary(found.map { ($0.calendarItemIdentifier, $0) }, uniquingKeysWith: { first, _ in first })
        return eventKit.sync { store in
            guard let list = store.calendar(withIdentifier: plan.listId) else { return [] }
            var saved: [ReminderWrite] = []
            for write in plan.writes {
                let existing = write.reminderId.flatMap { byId[$0] }
                let reminder = existing ?? EKReminder(eventStore: store)
                reminder.calendar = list
                reminder.title = write.title
                if existing == nil, let meeting = write.meetingTitle {
                    reminder.notes = String(localized: "From “\(meeting)” in \(appName)")
                }
                reminder.url = URL(string: write.url)
                reminder.dueDateComponents = write.due.map(Self.components)
                reminder.isCompleted = write.completed
                if (try? store.save(reminder, commit: false)) != nil { saved.append(write) }
            }
            for id in plan.deletes {
                if let reminder = byId[id] { try? store.remove(reminder, commit: false) }
            }
            return (try? store.commit()) != nil ? saved : []
        }
    }

    /// A reminder's due date as Rust's due: its day, and its time when it has one.
    private static func due(_ parts: DateComponents) -> TodoDue? {
        guard let year = parts.year, let month = parts.month, let day = parts.day else { return nil }
        let time = parts.hour.map { TodoDue.Time(hour: $0, minute: parts.minute ?? 0) }
        return TodoDue(year: year, month: month, day: day, time: time)
    }

    /// Rust's due as a reminder's due date: all-day without a time, at that local time with one.
    private static func components(_ due: TodoDue) -> DateComponents {
        DateComponents(
            calendar: .current, timeZone: due.time == nil ? nil : .current, year: due.year, month: due.month,
            day: due.day, hour: due.time?.hour, minute: due.time?.minute)
    }

    /// Hands the sent to-dos the app kept in `UserDefaults` to Rust, once.
    private func handOverOldState() async {
        guard let ids = UserDefaults.standard.stringArray(forKey: Self.oldSentKey) else { return }
        guard (try? await client.importRemindersSent(ids)) != nil else { return }
        UserDefaults.standard.removeObject(forKey: Self.oldSentKey)
    }

    /// Every reminder in `list`. Runs on the store's queue.
    private nonisolated func reminders(in list: EKCalendar, store: EKEventStore) -> [EKReminder] {
        let found = Mutexed<[EKReminder]>([])
        let done = DispatchSemaphore(value: 0)
        store.fetchReminders(matching: store.predicateForReminders(in: [list])) { reminders in
            found.value = reminders ?? []
            done.signal()
        }
        done.wait()
        return found.value
    }
}

/// A value handed across EventKit's completion handler.
private final class Mutexed<Value>: @unchecked Sendable {
    var value: Value

    init(_ value: Value) {
        self.value = value
    }
}
