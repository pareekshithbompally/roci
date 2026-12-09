import Client
import Foundation
import Observation
import UI

/// The Gallery (docs/plans/gallery.md): one folder at a time, newest first under its day, paged as it scrolls.
@Observable @MainActor
public final class GalleryViewModel {
    public typealias Day = DayGroup<GalleryItem>

    /// How many items one page asks for.
    static let pageSize = 60

    private let client: any BackendClient
    /// The folder shown; changing it loads that folder.
    public var kind: GalleryKind = .image {
        didSet {
            guard kind != oldValue else { return }
            selection.clear()
            items = []
            Task { await load(nil) }
            hasLoaded = false
            Task { await reload() }
        }
    }
    public private(set) var items: [GalleryItem] = []
    /// How many the folder holds.
    public private(set) var total = 0
    /// The item the keys act on, and the recording whose details show.
    public private(set) var selection = ListSelection()
    public private(set) var hasMore = false
    private var hasLoaded = false
    private var isLoading = false
    private var isLoadingMore = false
    /// Why the last page couldn't load.
    private var loadFailure: String?
    /// The last failed action, over the folder.
    public var failure: String?
    /// Asked before it's deleted.
    public var deleting: GalleryItem?
    /// Bumped by every reload, so a page that answers late for an older one is dropped.
    private var generation = 0
    private var listening: Task<Void, Never>?
    /// Items opened that the loaded folder doesn't hold, by path.
    private var found: [String: GalleryItem] = [:]
    /// The one player: the recording it holds (playing or paused) shows its pause button and progress.
    public let playback = AudioPlayback()
    public private(set) var loadedId: String?

    public init(client: any BackendClient) {
        self.client = client
    }

    public var days: [Day] { Day.group(items, by: \.createdAt) }

    public var phase: ListPhase {
        if let loadFailure { return .failed(loadFailure) }
        if !hasLoaded { return .firstLoad }
        if isLoadingMore { return .loadingMore }
        if items.isEmpty { return .empty }
        return isLoading ? .refreshing : .loaded
    }

    public func item(id: String) -> GalleryItem? { items.first { $0.id == id } }

    /// The item at app path `path`: a loaded one, or one looked up for a page (an image a chat shows).
    public func item(path: String) -> GalleryItem? { items.first { $0.path == path } ?? found[path] }

    /// Looks up the item at `path` when the folder hasn't loaded it (an image opened from a chat, or on a later page).
    public func find(path: String) async {
        guard item(path: path) == nil, let item = try? await client.getGalleryItem(path: path) else { return }
        found[path] = item
    }

    public var selected: GalleryItem? { selection.selectedId.flatMap(item(id:)) }

    public func fileURL(_ item: GalleryItem) -> URL { fileURL(path: item.path) }

    /// An app path as the file on disk.
    public func fileURL(path: String) -> URL { client.fileURL(path: path) }

    /// The tile's picture: the preview written beside the image when there is one, else the image.
    public func tileURL(_ item: GalleryItem) -> URL { client.fileURL(path: item.previewPath ?? item.path) }

    /// Loads the first page, then reloads when a kept file is added or deleted, or a chat goes with its images.
    public func load() async {
        await reload()
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .assetsChanged, .chatDeleted: await self?.reload()
                default: break
                }
            }
        }
    }

    /// The first pages again, as many items as are shown.
    func reload() async {
        await fetch(after: nil)
    }

    /// The next page, while there is one and none is loading.
    public func loadMore() async {
        guard hasMore, !isLoading, let last = items.last else { return }
        await fetch(after: last.cursor)
    }

    private func fetch(after cursor: ItemCursor?) async {
        generation += 1
        let current = generation
        let kind = kind
        let limit = cursor == nil ? max(Self.pageSize, items.count) : Self.pageSize
        isLoading = true
        isLoadingMore = cursor != nil
        do {
            let page = try await client.listGallery(kind: kind, before: cursor, limit: limit)
            let count = cursor == nil ? try await client.countGallery(kind: kind) : total
            guard current == generation else { return }
            items = cursor == nil ? page : items + page
            total = count
            hasMore = page.count == limit
            loadFailure = nil
        } catch {
            guard current == generation else { return }
            loadFailure = GalleryCopy.loadFailed
        }
        hasLoaded = true
        isLoading = false
        isLoadingMore = false
    }

    public func select(_ id: String) { selection.select(id) }
    public func toggleSelectedDetails() { selection.toggleSelectedDetails() }
    public func closeDetails() { selection.closeDetails() }

    /// ⓘ, Return or a double-click on a recording: its details, with it loaded so their player works.
    public func toggleDetails(_ id: String) {
        selection.toggleDetails(id)
        if selection.detailsId == id, loadedId != id { Task { await load(id) } }
    }

    /// The row's play button: the loaded recording plays or pauses; another loads and starts.
    public func play(_ id: String) async {
        selection.select(id)
        if loadedId != id { await load(id) }
        playback.toggle()
    }

    /// Space: plays or pauses the selected recording.
    public func playSelected() {
        guard let id = selection.selectedId else { return }
        Task { await play(id) }
    }

    /// Puts `id`'s recording in the player (nil empties it).
    private func load(_ id: String?) async {
        loadedId = id
        await playback.load(id.flatMap(item(id:)).map(fileURL))
    }

    /// ↑↓ (←→ on the grid) over the items shown.
    public func move(_ step: Int) {
        selection.move(step, in: items.map(\.id))
    }

    /// The image `step` away from the one at `path` among those loaded (the image page's ←→); nil at either end.
    public func neighbor(of path: String, step: Int) -> GalleryItem? {
        guard let index = items.firstIndex(where: { $0.path == path }), items.indices.contains(index + step) else {
            return nil
        }
        return items[index + step]
    }

    /// Save audio from a reply: speaks `text` in the read-aloud voice and keeps it here; whether it was saved.
    public func saveSpeech(_ text: String) async -> Bool {
        (try? await client.saveSpeech(text: text)) != nil
    }

    /// Deletes the recording asked about; when that fails the folder comes back from the backend, with a note.
    public func confirmDelete() async {
        guard let item = deleting else { return }
        deleting = nil
        items.removeAll { $0.id == item.id }
        total = max(total - 1, 0)
        selection.forget(item.id)
        if loadedId == item.id { await load(nil) }
        do {
            try await client.deleteAsset(id: item.id)
        } catch {
            failure = GalleryCopy.deleteFailed
            await reload()
        }
    }
}
