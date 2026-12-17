import Client
import Foundation
import Observation
import UI

/// One person, organization or project's page: what is known about it, read again as that changes.
@Observable @MainActor
public final class EntityViewModel {
    /// Meetings shown before Show All.
    static let meetingPreview = 5

    public let id: String
    private let client: any BackendClient
    /// Nil until it is read, or once nothing mentions it any more.
    public private(set) var detail: EntityDetail?
    /// The user said this is them.
    public private(set) var isSelf = false
    public var failure: String?
    /// Nothing read yet: the page has nothing to show.
    public private(set) var isOpening = true
    /// Its to-dos' actions; the rows are the page's own.
    let todos: TodosViewModel

    public init(client: any BackendClient, id: String) {
        self.client = client
        self.id = id
        todos = TodosViewModel(client: client)
    }

    /// The entity this page shows: the one `id` was merged into, when it was.
    private var currentId: String { detail?.entity.id ?? id }

    public var title: String { detail?.entity.name ?? PeopleCopy.title }

    /// Keeps the page current while it shows: read as it appears, then once for each burst of changes.
    public func follow() async {
        let changes = client.changes(\.changesEntities)
        await reload()
        for await _ in changes {
            await reload()
            try? await Task.sleep(for: Motion.saveDebounce)
        }
    }

    func reload() async {
        do {
            async let detail = client.getEntity(id: id)
            async let user = client.getSelf()
            let read = try await (detail: detail, user: user)
            self.detail = read.detail
            isSelf = read.user != nil && read.user?.id == read.detail?.entity.id
            if failure == PeopleCopy.loadFailed { failure = nil }
        } catch {
            failure = PeopleCopy.loadFailed
        }
        isOpening = false
    }

    public func setSelf() async {
        await attempt { try await self.client.setSelf(person: self.currentId) }
    }

    /// Makes `other` the same as this one, for good.
    public func combine(_ other: Entity) async {
        await attempt { try await self.client.mergeEntities(keep: self.currentId, other: other.id) }
    }

    private func attempt(_ work: () async throws -> Void) async {
        do {
            try await work()
            failure = nil
            await reload()
        } catch {
            failure = PeopleCopy.actionFailed
        }
    }
}
