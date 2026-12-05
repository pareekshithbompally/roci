import Client
import Foundation
import Observation

/// Settings › Storage: where the data is, how long each kind is kept, the space it takes, the search index and the
/// model catalog. Rust owns the periods, the figures, what is synced and what each action removes.
@Observable @MainActor
public final class StorageViewModel {
    /// An index job running: one scope at a time.
    public enum Indexing: Sendable, Equatable {
        case meetings, chats, all
    }

    public private(set) var settings = StorageSettings()
    public private(set) var indexing: Indexing?
    public private(set) var refreshingCatalog = false
    /// The last catalog refresh: true when it worked.
    public private(set) var catalogRefreshed: Bool?
    public let saving = SaveTracker()

    private let client: any BackendClient
    private let system: any SystemServices
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
    }

    public func load() async {
        await saving.load { settings = try await client.getStorageSettings() }
        follow()
    }

    private func refresh() async {
        if let settings = try? await client.getStorageSettings() { self.settings = settings }
    }

    public func revealDataFolder() {
        system.reveal(URL(filePath: settings.dataFolder, directoryHint: .isDirectory))
    }

    /// Whether a period removes items now: shorter than the one set (Forever is the longest).
    public func isShorter(_ days: Int?, than current: Int?) -> Bool {
        guard let days else { return false }
        guard let current else { return true }
        return days < current
    }

    public func setRetention(_ retentionClass: RetentionClass, days: Int?) async {
        if let i = settings.retention.firstIndex(where: { $0.retentionClass == retentionClass }) {
            settings.retention[i].days = days
        }
        await saving.run { try await client.updateStorage(.setRetention(retentionClass, days: days)) }
        await refresh()
    }

    public func deleteAll(_ retentionClass: RetentionClass) async {
        await saving.run(failing: String(localized: "Couldn’t delete it. Nothing was removed.")) {
            try await client.deleteAll(retentionClass)
        }
        await refresh()
    }

    public func clearCache() async {
        settings.cacheBytes = 0
        await saving.run { try await client.clearCache() }
        await refresh()
    }

    public func reindex(_ scope: Indexing) async {
        guard indexing == nil else { return }
        indexing = scope
        let failure =
            switch scope {
            case .meetings: String(localized: "Couldn’t re-index meetings")
            case .chats: String(localized: "Couldn’t re-index chats")
            case .all: String(localized: "Couldn’t rebuild the index")
            }
        await saving.run(failing: failure) {
            switch scope {
            case .meetings: try await client.rebuildIndex(.meetings)
            case .chats: try await client.rebuildIndex(.chats)
            case .all: try await client.rebuildIndex(.all)
            }
        }
        indexing = nil
        await refresh()
    }

    public func refreshCatalog() async {
        refreshingCatalog = true
        catalogRefreshed = await client.refreshModelCatalog()
        refreshingCatalog = false
    }

    /// Re-reads the figures as the backend changes them (an import, a purge, the indexer).
    private func follow() {
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .meetingDeleted, .chatDeleted, .indexRebuilt, .settingChanged(.storageRetention):
                    await self?.refresh()
                default: break
                }
            }
        }
    }
}
