import Client
import Foundation
import Observation
import UI

/// The Gallery: one folder at a time, newest first under its date, paged as it scrolls.
@Observable @MainActor
public final class GalleryViewModel {
    public typealias Day = DayGroup<GalleryItem>

    typealias Items = PagedList<GalleryItem, ItemCursor, Int>

    private let client: any BackendClient
    /// The folder shown; changing it shows that folder, its pages read again.
    public var kind: GalleryKind = .image {
        didSet {
            guard kind != oldValue else { return }
            selection.clear()
            Task { await load(nil) }
            Task { await reload() }
        }
    }
    /// Each folder's items, newest first, a page at a time; each keeps its rows while the other shows.
    private let images: Items
    private let audio: Items
    /// The artifacts, of `tag` alone when one is picked.
    @ObservationIgnored private lazy var artifacts = Self.folder(.artifact, client: client) { [weak self] in self?.tag }
    /// The tag the Artifacts folder shows alone; nil for all.
    public var tag: String? {
        didSet {
            guard tag != oldValue else { return }
            Task { await artifacts.load(Self.fetch(.artifact, client: client) { [weak self] in self?.tag }) }
        }
    }
    /// Every tag an artifact carries, for the filter.
    public private(set) var tags: [String] = []
    /// Where each folder was left.
    private let imagesPlace = PagePlace()
    private let audioPlace = PagePlace()
    private let artifactsPlace = PagePlace()
    /// The item the keys act on, and the recording whose details show.
    public private(set) var selection = ListSelection()
    /// The last failed action, over the folder.
    public var failure: String?
    /// Asked before it's deleted.
    public var deleting: GalleryItem?
    private var listening: Task<Void, Never>?
    /// Items opened that the loaded folder doesn't hold, by path.
    private var found: [String: GalleryItem] = [:]
    /// The one player: the recording it holds (playing or paused) shows its pause button and progress.
    public let playback = AudioPlayback()
    public private(set) var loadedId: String?

    public init(client: any BackendClient) {
        self.client = client
        images = Self.folder(.image, client: client)
        audio = Self.folder(.audio, client: client)
    }

    /// A folder's pages, newest first, of `tag` alone when it gives one; the first brings how many it holds.
    private static func folder(
        _ kind: GalleryKind, client: any BackendClient, tag: @escaping @MainActor () -> String? = { nil }
    ) -> Items {
        Items(failure: GalleryCopy.loadFailed, fetch: fetch(kind, client: client, tag: tag))
    }

    /// A folder's pages, newest first, with its count beside the first.
    private static func fetch(
        _ kind: GalleryKind, client: any BackendClient, tag: @escaping @MainActor () -> String?
    ) -> Items.Fetch {
        { after, limit in
            let items = try await client.listGallery(kind: kind, tag: tag(), before: after, limit: limit)
            let total = after == nil ? try await client.countGallery(kind: kind, tag: tag()) : nil
            return .resuming(items, limit: limit, summary: total, cursor: \.cursor)
        }
    }

    private var shown: Items {
        switch kind {
        case .image: images
        case .audio: audio
        case .artifact: artifacts
        }
    }

    /// Where the folder shown was left.
    var place: PagePlace {
        switch kind {
        case .image: imagesPlace
        case .audio: audioPlace
        case .artifact: artifactsPlace
        }
    }

    public var items: [GalleryItem] { shown.items }
    /// How many the folder holds.
    public var total: Int { shown.summary ?? 0 }
    public var days: [Day] { Day.group(items, by: \.createdAt) }
    public var phase: ListPhase { shown.phase() }
    public var paging: Paging { shown.paging() }

    /// Memory pressure: each folder cut back to its first page.
    func trimToFirstPage() async {
        await images.trimToFirstPage()
        await audio.trimToFirstPage()
        await artifacts.trimToFirstPage()
    }

    public func item(id: String) -> GalleryItem? { items.first { $0.id == id } }

    /// The item at app path `path`: a loaded one, or one looked up for a page (an image a chat shows).
    public func item(path: String) -> GalleryItem? { items.first { $0.path == path } ?? found[path] }

    /// The image its page shows now (it pages through its neighbours), so the page's title follows it.
    public var viewing: String?

    /// The images an image's page pages through: the folder's loaded images it is among, else itself alone.
    public func pages(around path: String) -> [GalleryItem] {
        let images = items.filter { $0.kind == .image }
        if images.contains(where: { $0.path == path }) { return images }
        return item(path: path).map { [$0] } ?? []
    }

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

    /// Loads the first page, then follows kept files added or deleted, and chats deleted with their files.
    public func load() async {
        await reload()
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .assetsChanged, .lagged: await self?.reload()
                case .chatDeleted(let id): await self?.dropChat(id)
                default: break
                }
            }
        }
    }

    /// The shown folder's pages shown again; the Artifacts folder's tags with it.
    func reload() async {
        await shown.refresh()
        guard kind == .artifact else { return }
        tags = (try? await client.listArtifactTags()) ?? tags
        if let tag, !tags.contains(tag) { self.tag = nil }
    }

    /// A chat gone with its files: out of every folder at once, then the count read again.
    private func dropChat(_ id: String) async {
        images.remove { $0.chatId == id }
        audio.remove { $0.chatId == id }
        artifacts.remove { $0.chatId == id }
        await reload()
    }

    public func select(_ id: String) { selection.select(id) }
    public func toggleSelectedDetails() { selection.toggleSelectedDetails() }
    public func closeDetails(_ id: String) { selection.closeDetails(id) }

    /// What a saved reply is saying at the player's position, while it is the one loaded.
    public func spoken(in item: GalleryItem) -> SpokenHighlight? {
        guard loadedId == item.id else { return nil }
        let now = UInt64(max(playback.position, 0) * 1000)
        return .reached(item.marks.filter { $0.atMs <= now })
    }

    /// A click, ⓘ or Return on a recording: its details, with it loaded so their player works.
    public func toggleDetails(_ id: String) {
        selection.toggleDetails(id)
        if selection.detailsId == id, loadedId != id { Task { await load(id) } }
    }

    /// The row's play button: the loaded recording plays or pauses; another loads and starts.
    public func play(_ id: String) async {
        selection.select(id)
        if loadedId != id { await load(id) }
        guard loadedId == id else { return }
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
        let url = id.flatMap(item(id:)).map(fileURL)
        if let url { await client.bringFile(url) }
        // Another was asked for while this one was on its way.
        guard loadedId == id else { return }
        if let url, !FileManager.default.fileExists(atPath: url.path(percentEncoded: false)) {
            (loadedId, failure) = (nil, GalleryCopy.playFailed)
            return await playback.load(nil)
        }
        await playback.load(url)
    }

    /// ↑↓ (←→ on the grid) over the items shown.
    public func move(_ step: Int) {
        selection.move(step, in: items.map(\.id))
    }

    /// Save audio from a reply: speaks `text` in the read-aloud voice and keeps it here; whether it was saved.
    public func saveSpeech(_ text: String) async -> Bool {
        (try? await client.saveSpeech(text: text)) != nil
    }

    /// Deletes `item` (an image, a recording or an artifact); when that fails the folder comes back from the backend, with a note.
    public func delete(_ item: GalleryItem) async {
        deleting = nil
        shown.remove { $0.id == item.id }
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
