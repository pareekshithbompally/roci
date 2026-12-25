import Client
import Foundation
import Observation
import UI

/// One person, organization or project's page, or the user's own card: what is known about it, read again as that changes.
@Observable @MainActor
public final class EntityViewModel {
    /// Meetings shown before Show All.
    static let meetingPreview = 5

    /// Nil: the user's own, whoever that is.
    public let id: String?
    private let client: any BackendClient
    /// Nil until it is read, or once it is out of People.
    public private(set) var detail: EntityDetail?
    /// The user said this is them.
    public private(set) var isSelf = false
    public var failure: String?
    /// Nothing read yet: the page has nothing to show.
    public private(set) var isOpening = true
    /// Its to-dos' actions; the rows are the page's own.
    let todos: TodosViewModel
    let editor: ProfileEditor

    public init(client: any BackendClient, id: String?) {
        self.client = client
        self.id = id
        todos = TodosViewModel(client: client)
        editor = ProfileEditor(client: client)
    }

    /// The entity this page shows: the one `id` was merged into, when it was.
    private var currentId: String? { detail?.entity.id ?? id }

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
            let user = try await client.getSelf()
            let shown = id ?? user?.id
            detail = if let shown { try await client.getEntity(id: shown) } else { nil }
            isSelf = user != nil && user?.id == detail?.entity.id
            offerOwnCard()
            if failure == PeopleCopy.loadFailed { failure = nil }
        } catch {
            failure = PeopleCopy.loadFailed
        }
        isOpening = false
    }

    /// No card of their own yet: its fields stand ready, until they say who they are some other way.
    private func offerOwnCard() {
        guard id == nil else { return }
        if detail == nil, !editor.isEditing { editor.beginOwn() }
        if detail != nil, editor.isBlank { editor.cancel() }
    }

    public func setSelf() async {
        guard let person = currentId else { return }
        await attempt { try await self.client.setSelf(person: person) }
    }

    /// Makes `other` the same as this one, for good.
    public func combine(_ other: Entity) async {
        guard let kept = currentId else { return }
        await attempt { try await self.client.mergeEntities(keep: kept, other: other.id) }
    }

    /// Takes it out of People, with the memories about it; whether it went.
    func remove() async -> Bool {
        guard let entity = currentId else { return false }
        await attempt { try await self.client.removeEntity(id: entity) }
        return failure == nil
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
