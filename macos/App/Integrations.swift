import Client
import Foundation

/// Runs the system integrations on the backend's events (ADR 0011): Spotlight, Apple Notes and Reminders. Each
/// checks its own switch, so turning one off in Settings stops it at the next event.
@MainActor
final class Integrations {
    let spotlight: SpotlightIndexer
    let notes: NotesExporter
    let reminders: RemindersSync
    private let client: any BackendClient
    private var listening: Task<Void, Never>?
    private var remindersPending: Task<Void, Never>?
    /// Whether the waiting Reminders sync pushes the to-dos out (not only pulls).
    private var pushPending = false

    init(client: any BackendClient, identity: AppIdentity, eventKit: EventKitStore) {
        self.client = client
        spotlight = SpotlightIndexer(client: client, bundleId: identity.bundleId)
        notes = NotesExporter(client: client)
        reminders = RemindersSync(
            client: client, eventKit: eventKit, scheme: identity.urlScheme, appName: identity.displayName)
    }

    func start() {
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            await self?.applySettings()
            for await event in events {
                await self?.receive(event)
            }
        }
    }

    /// Reminders changed (any app): pull its changes once the burst of change notifications settles.
    func remindersChanged() {
        syncReminders(pullOnly: true)
    }

    private func receive(_ event: AppEvent) async {
        switch event {
        case .meetingUpdated(let id):
            await spotlight.meetingSaved(id)
            await notes.meetingSaved(id)
            syncReminders()
        case .meetingDeleted(let id):
            await spotlight.meetingDeleted(id)
            syncReminders()
        case .todosChanged:
            syncReminders()
        case .settingChanged(.spotlightIntegration):
            await applySettings()
        case .settingChanged(.remindersIntegration):
            syncReminders()
        case .lagged:
            await applySettings()
            syncReminders()
        default:
            break
        }
    }

    private func applySettings() async {
        await spotlight.setEnabled((try? await client.getIntegration(.spotlight))?.enabled == true)
    }

    private func syncReminders(pullOnly: Bool = false) {
        // A pull never replaces a waiting push: the push brings Reminders' changes back too.
        let push = !pullOnly || pushPending
        remindersPending?.cancel()
        pushPending = push
        remindersPending = Task { [weak self, reminders] in
            try? await Task.sleep(for: .milliseconds(800))
            guard !Task.isCancelled else { return }
            self?.pushPending = false
            if push { await reminders.reconcile() } else { await reminders.pull() }
        }
    }
}
