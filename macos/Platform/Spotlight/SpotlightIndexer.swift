import Client
import CoreSpotlight
import Foundation
import UniformTypeIdentifiers

/// Meetings in Core Spotlight while the integration is on (ADR 0011): title, overview, notes, to-dos and attendees,
/// never the transcript. Saves are batched a second apart; turning it off clears every item.
actor SpotlightIndexer {
    private let client: any BackendClient
    private let domain: String
    private var enabled = false
    private var pending: Set<String> = []
    private var flush: Task<Void, Never>?

    init(client: any BackendClient, bundleId: String) {
        self.client = client
        domain = bundleId + ".meetings"
    }

    /// Turns indexing on (everything is indexed again) or off (everything is removed).
    func setEnabled(_ on: Bool) async {
        guard on != enabled else { return }
        enabled = on
        pending = []
        if on {
            await indexAll()
        } else {
            try? await CSSearchableIndex.default().deleteSearchableItems(withDomainIdentifiers: [domain])
        }
    }

    func meetingSaved(_ id: String) {
        guard enabled else { return }
        pending.insert(id)
        flush?.cancel()
        flush = Task {
            try? await Task.sleep(for: .seconds(1))
            guard !Task.isCancelled else { return }
            await indexPending()
        }
    }

    func meetingDeleted(_ id: String) async {
        guard enabled else { return }
        pending.remove(id)
        try? await CSSearchableIndex.default().deleteSearchableItems(withIdentifiers: [id])
    }

    private func indexPending() async {
        let ids = Array(pending)
        pending = []
        await index(ids)
    }

    private func indexAll() async {
        var cursor: ItemCursor?
        while enabled {
            guard let page = try? await client.listItems(before: cursor, limit: 50, filter: ItemFilter(kind: .meeting)),
                !page.isEmpty
            else { return }
            await index(page.compactMap { if case .meeting(let meeting) = $0 { meeting.id } else { nil } })
            cursor = page.last?.cursor
        }
    }

    private func index(_ ids: [String]) async {
        var items: [CSSearchableItem] = []
        for id in ids {
            guard let meeting = try? await client.getMeeting(id: id) else { continue }
            let todos = (try? await client.listMeetingTodos(meetingId: id)) ?? []
            items.append(item(for: meeting, todos: todos))
        }
        guard !items.isEmpty else { return }
        try? await CSSearchableIndex.default().indexSearchableItems(items)
    }

    private func item(for meeting: MeetingDetail, todos: [TodoItem]) -> CSSearchableItem {
        let overview = meeting.summary.map(\.overview)?.trimmingCharacters(in: .whitespacesAndNewlines)
        let lines = ([overview].compactMap { $0 } + [meeting.notes.text] + todos.map(\.text))
            .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
        let attributes = CSSearchableItemAttributeSet(contentType: .text)
        attributes.title = meeting.title
        attributes.contentDescription = overview?.isEmpty == false ? overview : nil
        attributes.textContent = lines.joined(separator: "\n")
        attributes.keywords = meeting.participants
        attributes.contentCreationDate = meeting.createdAt
        let item = CSSearchableItem(uniqueIdentifier: meeting.id, domainIdentifier: domain, attributeSet: attributes)
        item.expirationDate = .distantFuture
        return item
    }
}
