import AppKit
import EventKit
import Foundation

/// The app's one EventKit store, shared by the calendar and Reminders (a store is slow to create and holds a
/// calendar-daemon connection). Every read and write runs on its queue, off the main thread and one at a time.
final class EventKitStore: @unchecked Sendable {
    enum Access: Sendable {
        case authorized
        case denied
        case notDetermined
        case restricted
    }

    let store = EKEventStore()
    private let queue = DispatchQueue(label: "eventkit")
    /// Entity types granted in this run, touched only on `queue`: the status can lag a grant until relaunch.
    private var grantedThisRun: Set<UInt> = []

    /// Runs `work` on the store's queue.
    func sync<T>(_ work: (EKEventStore) throws -> T) rethrows -> T {
        try queue.sync { try work(store) }
    }

    /// Asks for full access (macOS prompts only while undecided). A store made before the grant is reset to read
    /// with it.
    func requestAccess(to type: EKEntityType) async throws -> Bool {
        let granted =
            type == .event
            ? try await store.requestFullAccessToEvents() : try await store.requestFullAccessToReminders()
        if granted {
            queue.sync {
                grantedThisRun.insert(type.rawValue)
                store.reset()
            }
        }
        return granted
    }

    /// The access without prompting. An answered prompt never becomes undecided again, so a lagging
    /// `notDetermined` after a grant reads as granted.
    func access(to type: EKEntityType) -> Access {
        let grantedHere = queue.sync { grantedThisRun.contains(type.rawValue) }
        switch EKEventStore.authorizationStatus(for: type) {
        case .fullAccess: return .authorized
        case .notDetermined: return grantedHere ? .authorized : .notDetermined
        case .writeOnly, .denied: return .denied
        case .restricted: return .restricted
        @unknown default: return .notDetermined
        }
    }

    /// Asks the store to pull remote accounts (iCloud, Exchange, Google) if stale; `EKEventStoreChanged` follows.
    func refreshSources() {
        queue.async { [self] in store.refreshSourcesIfNecessary() }
    }

    /// Calls `onChange` whenever upcoming events may differ: the store changed (any app), a new day, a clock or
    /// time-zone change, or the Mac woke. Returns the observers to keep.
    func observeChanges(_ onChange: @escaping @Sendable () -> Void) -> [any NSObjectProtocol] {
        let center = NotificationCenter.default
        var observers = [
            center.addObserver(forName: .EKEventStoreChanged, object: store, queue: nil) { _ in onChange() }
        ]
        for name in [Notification.Name.NSCalendarDayChanged, .NSSystemClockDidChange, .NSSystemTimeZoneDidChange] {
            observers.append(center.addObserver(forName: name, object: nil, queue: nil) { _ in onChange() })
        }
        observers.append(
            NSWorkspace.shared.notificationCenter.addObserver(
                forName: NSWorkspace.didWakeNotification, object: nil, queue: nil
            ) { [weak self] _ in
                self?.refreshSources()
                onChange()
            })
        return observers
    }
}
