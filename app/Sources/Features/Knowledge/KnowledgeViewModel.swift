import Client
import Foundation
import Observation

/// Knowledge's kept files, each with its index state, by scope and search (docs/plans/knowledge.md).
@Observable @MainActor
public final class KnowledgeViewModel {
    public enum Scope: Hashable, CaseIterable, Sendable {
        case all, documents, notes
    }

    /// The most the screen loads.
    static let limit = 500

    private let client: any BackendClient
    public private(set) var all: [KnowledgeFile] = []
    public var query = ""
    public var scope: Scope = .all
    /// The row the keys act on.
    public private(set) var selectedId: String?
    public private(set) var isLoading = true
    /// The last failed action, over the list.
    public var failure: String?
    /// Asked before it's deleted.
    public var deleting: KnowledgeFile?
    private var listening: Task<Void, Never>?
    /// Files opened that the loaded list doesn't hold (older than its limit), by path.
    private var found: [String: KnowledgeFile] = [:]
    /// Files deleted here: a reload that read the list before the delete leaves them out.
    private var deletingIds: Set<String> = []

    public init(client: any BackendClient) {
        self.client = client
    }

    public var hasAny: Bool { !all.isEmpty }

    /// The files the scope and the search keep.
    public var shown: [KnowledgeFile] {
        let query = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return all.filter { item in
            let inScope =
                switch scope {
                case .all: true
                case .documents: !item.isNote
                case .notes: item.isNote
                }
            return inScope && (query.isEmpty || item.name.localizedStandardContains(query))
        }
    }

    public var days: [DayGroup<KnowledgeFile>] { DayGroup.group(shown, by: \.addedAt) }

    public func item(path: String) -> KnowledgeFile? { all.first { $0.path == path } ?? found[path] }

    /// Looks up the kept file at `path` when the list doesn't hold it (a file opened from a chat).
    public func find(path: String) async {
        guard item(path: path) == nil, let file = try? await client.getKnowledgeFile(path: path) else { return }
        found[path] = file
    }

    public func fileURL(_ path: String) -> URL { client.fileURL(path: path) }

    /// Loads the files, then follows the index: a file added, or read (or not), reloads them.
    public func load() async {
        await reload()
        isLoading = false
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .fileAdded, .sourceIndexed(ownerKind: "file", _, _), .indexRebuilt: await self?.reload()
                default: break
                }
            }
        }
    }

    private func reload() async {
        do {
            all = try await client.listKnowledge(limit: Self.limit).filter { !deletingIds.contains($0.id) }
        } catch {
            failure = KnowledgeCopy.loadFailed
        }
    }

    /// Adds files from disk: a recording comes in as a meeting (transcribed, then searched), anything else copied in.
    public func add(_ urls: [URL]) async {
        for url in urls {
            let reading = url.startAccessingSecurityScopedResource()
            defer { if reading { url.stopAccessingSecurityScopedResource() } }
            do {
                if url.isRecording {
                    let title = url.deletingPathExtension().lastPathComponent
                    _ = try await client.importMeeting(ImportInput(title: title, audioPath: url.path))
                } else {
                    _ = try await client.addToKnowledge(source: url, mediaType: url.mediaType)
                }
            } catch {
                failure = KnowledgeCopy.addFailed
            }
        }
        if listening == nil { await reload() }
    }

    /// Saves text (an answer) as a note; whether it was saved.
    public func saveToKnowledge(title: String, text: String) async -> Bool {
        guard (try? await client.saveToKnowledge(title: title, text: text)) != nil else { return false }
        if listening == nil { await reload() }
        return true
    }

    public func select(_ id: String) { selectedId = id }

    /// Selects the next (`step` 1) or previous (-1) row shown, or the first when none is.
    public func move(_ step: Int) {
        let ids = days.flatMap(\.items).map(\.id)
        guard !ids.isEmpty else { return }
        let next = selectedId.flatMap { ids.firstIndex(of: $0) }.map { ids[min(max($0 + step, 0), ids.count - 1)] }
        selectedId = next ?? ids.first
    }

    public var selected: KnowledgeFile? { all.first { $0.id == selectedId } }

    /// Deletes the file asked about; it comes back, with a note, when that fails.
    public func confirmDelete() async {
        guard let item = deleting else { return }
        deleting = nil
        deletingIds.insert(item.id)
        all.removeAll { $0.id == item.id }
        found[item.path] = nil
        if selectedId == item.id { selectedId = nil }
        do {
            try await client.deleteAsset(id: item.id)
        } catch {
            deletingIds.remove(item.id)
            all.append(item)
            failure = KnowledgeCopy.deleteFailed
        }
    }
}
