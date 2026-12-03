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

    init(client: any BackendClient, identity: AppIdentity, eventKit: EventKitStore) {
        self.client = client
        spotlight = SpotlightIndexer(client: client, bundleId: identity.bundleId)
        notes = NotesExporter(client: client, appName: identity.displayName)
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

    /// Reminders changed (any app): pull completion once the burst of change notifications settles.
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
        case .settingChanged(let key) where key == SettingKey.spotlightIntegration.rawValue:
            await applySettings()
        case .settingChanged(let key) where key == SettingKey.remindersIntegration.rawValue:
            syncReminders()
        case .lagged:
            await applySettings()
            syncReminders()
        default:
            break
        }
    }

    private func applySettings() async {
        await spotlight.setEnabled(await client.isIntegrationOn(.spotlightIntegration))
    }

    private func syncReminders(pullOnly: Bool = false) {
        remindersPending?.cancel()
        remindersPending = Task { [reminders] in
            try? await Task.sleep(for: .milliseconds(800))
            guard !Task.isCancelled else { return }
            if pullOnly { await reminders.pull() } else { await reminders.reconcile() }
        }
    }
}
