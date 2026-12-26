#if os(macOS)
    import Client
    import Foundation
    import Observation
    import UI

    /// Knowledge's kept files, each with its index state, by scope and search.
    @Observable @MainActor
    public final class KnowledgeViewModel {
        /// Where its list was left.
        let place = PagePlace()
        typealias Files = PagedList<KnowledgeFile, ItemCursor, Int>
        typealias Hits = PagedList<KnowledgeHit, String, Void>

        private let client: any BackendClient
        /// The kept files `show` picks, newest first, a page at a time; kept while searching.
        private let listed: Files
        /// The shown query's hits, best first, a page at a time.
        private let found: Hits
        public var query = "" {
            didSet { if query != oldValue { scheduleSearch() } }
        }
        /// Which files show (the toolbar's Show menu); Rust picks them.
        public var show: KnowledgeShow = .all {
            didSet { if show != oldValue { Task { await reopen() } } }
        }
        /// The query whose hits `found` holds; empty: the files show.
        private var searched = ""
        private let typing = TypingPause()
        /// The row the keys act on.
        public private(set) var selection = ListSelection()
        /// The last failed action, over the list.
        public var failure: String?
        /// Asked before it's deleted.
        public var deleting: KnowledgeFile?
        private var listening: Task<Void, Never>?
        /// Files opened that the loaded list doesn't hold (on a later page), by path.
        private var opened: [String: KnowledgeFile] = [:]
        /// Markdown files opened to write in, by path: each read once, then ahead of Rust's copy until it saves.
        private var texts: [String: PendingText] = [:]
        /// PDFs open to read and mark up, by path; one left stays only until it is saved.
        private var markups: [String: DocumentMarkup] = [:]

        /// Where a chat's source last pointed in each document, by path.
        private var pointed: [String: DocumentPlace] = [:]
        /// Counts the times a document was opened at a place.
        private var visits = 0

        public init(client: any BackendClient) {
            self.client = client
            listed = Files(failure: KnowledgeCopy.loadFailed, fetch: Self.files(client, show: .all))
            found = Hits(failure: KnowledgeCopy.loadFailed)
        }

        /// Pages of the files `show` picks; the first brings how many there are.
        private static func files(_ client: any BackendClient, show: KnowledgeShow) -> Files.Fetch {
            { after, limit in
                let files = try await client.listKnowledge(show: show, before: after, limit: limit)
                let total = after == nil ? try await client.countKnowledge(show: show) : nil
                return .resuming(files, limit: limit, summary: total, cursor: \.cursor)
            }
        }

        /// Pages of the files matching `text` that `show` picks.
        private static func hits(_ client: any BackendClient, _ text: String, show: KnowledgeShow) -> Hits.Fetch {
            { after, limit in
                let page = try await client.searchKnowledge(query: text, show: show, cursor: after, limit: limit)
                return .init(items: page.hits, next: page.next)
            }
        }

        private var isSearching: Bool { !searched.isEmpty }

        /// The files shown: the shown query's hits in Rust's order, else every file `show` picks.
        public var shown: [KnowledgeFile] { isSearching ? found.items.map(\.file) : listed.items }

        /// How many files the list holds: the hits read so far while searching, else every file `show` picks.
        public var count: Int { isSearching ? found.items.count : listed.summary ?? 0 }

        /// The count is the hits read so far, more still to come.
        public var countIsPartial: Bool { isSearching && found.hasMore }

        /// Memory pressure: each list cut back to its first page.
        func trimToFirstPage() async {
            await listed.trimToFirstPage()
            await found.trimToFirstPage()
        }

        /// Where the list stands: loading, nothing kept yet, nothing matching, or its rows.
        public var phase: ListPhase { isSearching ? found.phase(matching: true) : listed.phase(matching: show != .all) }
        public var paging: Paging { isSearching ? found.paging(matching: true) : listed.paging(matching: show != .all) }

        /// A file's matched words in its name, while searching.
        public func nameRanges(_ item: KnowledgeFile) -> [Range<Int>] {
            guard isSearching else { return [] }
            return found.items.first { $0.id == item.id }?.nameRanges.map(\.bytes) ?? []
        }

        /// Searches the files through Rust once typing settles; an empty query shows the files again at once.
        private func scheduleSearch() {
            typing.cancel()
            let text = query.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !text.isEmpty else {
                searched = ""
                return
            }
            typing.restart { [weak self] in
                guard let self else { return }
                searched = text
                await found.load(Self.hits(client, text, show: show))
            }
        }

        /// The list for the Show menu as it is now: the files, and the search's hits when one is on.
        private func reopen() async {
            await listed.load(Self.files(client, show: show))
            if isSearching { await found.load(Self.hits(client, searched, show: show)) }
        }

        public var days: [DayGroup<KnowledgeFile>] { DayGroup.group(shown, by: \.addedAt) }

        public func item(path: String) -> KnowledgeFile? {
            listed.items.first { $0.path == path } ?? found.items.first { $0.file.path == path }?.file ?? opened[path]
        }

        /// Looks up the kept file at `path` when the list doesn't hold it (a file opened from a chat, or further down).
        public func find(path: String) async {
            guard item(path: path) == nil, let file = try? await client.getKnowledgeFile(path: path) else { return }
            opened[path] = file
        }

        public func fileURL(_ path: String) -> URL { client.fileURL(path: path) }

        /// The Markdown file at `path` as it is being written; nil until `readText` has read it.
        public func text(path: String) -> PendingText? { texts[path] }

        /// Where the document at `path` was last opened; nil when opened as a whole.
        func documentPlace(path: String) -> DocumentPlace? { pointed[path] }

        /// Opens the document at `path` at `place`, again each time; nil opens it as a whole.
        func point(to place: DocumentPlace?, in path: String) {
            visits += 1
            pointed[path] = place
            pointed[path]?.visit = visits
        }

        /// Reads the Markdown file at `path` as it is now, unless edits made here are still saving.
        public func readText(path: String) async {
            let words = await DocumentView.text(of: fileURL(path))
            if let text = texts[path] {
                text.received(words)
            } else {
                texts[path] = PendingText(words, failureNote: KnowledgeCopy.notSaved) { [client] text in
                    try await client.saveKnowledgeText(path: path, text: text)
                }
            }
        }

        /// The PDF at `path` while its page is up; nil until `openMarkup` has opened it.
        func markup(path: String) -> DocumentMarkup? { markups[path] }

        /// Opens the PDF at `path` to read and mark up, in the look last used.
        func openMarkup(path: String) async {
            if let markup = markups[path] { return markup.isShown = true }
            let style = try? await client.getMarkupStyle()
            guard !Task.isCancelled, markups[path] == nil else { return }
            markups[path] = DocumentMarkup(path: path, look: style.map(MarkupLook.init) ?? .standard, client: client)
        }

        /// Its page was left: saves it and lets it go, unless the save failed or it was opened again meanwhile.
        func leaveMarkup(path: String) async {
            guard let markup = markups[path] else { return }
            markup.isShown = false
            await markup.finish()
            if !markup.isShown, !markup.pdf.hasUnsaved { markups[path] = nil }
        }

        /// Writes what is still on its way: every file's words and marks not saved yet.
        public func finishWrites() async {
            for text in texts.values { await text.flush() }
            for markup in markups.values { await markup.finish() }
        }

        /// Loads the first page, then follows the index: a file added reads the pages shown again.
        public func load() async {
            await reload()
            guard listening == nil else { return }
            let events = client.events()
            listening = Task { [weak self] in
                for await event in events {
                    switch event {
                    case .fileAdded, .indexRebuilt: await self?.reload()
                    case .sourceProgressed(ownerKind: "file", let id, let done, let total):
                        self?.indexing.update(id, done: done, total: total)
                    case .sourceIndexed(ownerKind: "file", let id, _):
                        self?.indexing.finish(id)
                        await self?.reread(id)
                    default: break
                    }
                }
            }
        }

        /// The pages shown again.
        private func reload() async {
            await listed.refresh()
            if isSearching { await found.refresh() }
        }

        /// One file's row read again (its index state changed), wherever it is shown.
        private func reread(_ id: String) async {
            guard let path = item(id: id)?.path else { return }
            await reread(path: path)
        }

        /// The file at `path` read again, in the list, the search and an open document page.
        private func reread(path: String) async {
            guard let file = try? await client.getKnowledgeFile(path: path) else { return }
            listed.update(file.id) { $0 = file }
            found.update(file.id) { $0.file = file }
            if opened[path] != nil { opened[path] = file }
        }

        private func item(id: String) -> KnowledgeFile? {
            shown.first { $0.id == id } ?? listed.items.first { $0.id == id }
        }

        /// PDFs and images picked to add, with each one's picture count, waiting on the add sheet's pictures choice.
        public var pendingAdd: PendingFiles?
        /// How far each file being read has come, by its id.
        public private(set) var indexing = IndexProgress()

        /// Adds files: recordings as meetings, other files at once, PDFs and images after the add sheet's pictures choice.
        public func add(_ urls: [URL]) async {
            await importRecordings(urls.filter(\.isImportableRecording))
            let files = urls.filter { !$0.isImportableRecording }
            await copyIn(files.filter { !$0.canBePictured }, pictures: false)
            let pictured = files.filter(\.canBePictured)
            if !pictured.isEmpty {
                pendingAdd = PendingFiles(pictured, purpose: .knowledge)
            }
        }

        /// The add sheet's answer: copies the waiting files in, their pages searched as pictures when `pictures`.
        public func confirmAdd(pictures: Bool) async {
            guard let pending = pendingAdd else { return }
            pendingAdd = nil
            await copyIn(pending.files.map(\.url), pictures: pictures)
        }

        /// Turns searching a file's pages (or the image) as pictures on or off.
        public func setPictures(_ file: KnowledgeFile, on: Bool) async {
            do {
                try await client.setFilePictures(path: file.path, on: on)
                await reread(path: file.path)
            } catch {
                failure = KnowledgeCopy.addFailed
            }
        }

        private func importRecordings(_ urls: [URL]) async {
            for url in urls {
                await reading(url) {
                    let title = url.deletingPathExtension().lastPathComponent
                    _ = try await client.importMeeting(ImportInput(title: title, audioPath: url.path))
                }
            }
        }

        private func copyIn(_ urls: [URL], pictures: Bool) async {
            guard !urls.isEmpty else { return }
            for url in urls {
                await reading(url) {
                    _ = try await client.addToKnowledge(source: url, mediaType: url.mediaType, pictures: pictures)
                }
            }
            if listening == nil { await reload() }
        }

        /// Runs `work` with the file opened for reading (a picked file is security-scoped); a failure leaves a note.
        private func reading(_ url: URL, _ work: () async throws -> Void) async {
            let opened = url.startAccessingSecurityScopedResource()
            defer { if opened { url.stopAccessingSecurityScopedResource() } }
            do { try await work() } catch { failure = KnowledgeCopy.addFailed }
        }

        /// Saves text (an answer) as a note; whether it was saved.
        public func saveToKnowledge(title: String, text: String) async -> Bool {
            guard (try? await client.saveToKnowledge(title: title, text: text)) != nil else { return false }
            if listening == nil { await reload() }
            return true
        }

        public func select(_ id: String) { selection.select(id) }

        /// ↑↓ over the rows shown.
        public func move(_ step: Int) {
            selection.move(step, in: days.flatMap(\.items).map(\.id))
        }

        public var selected: KnowledgeFile? { selection.selectedId.flatMap(item(id:)) }

        /// Deletes `item` at once; a failure brings the list back, with a note.
        public func delete(_ item: KnowledgeFile) async {
            deleting = nil
            listed.remove { $0.id == item.id }
            found.remove { $0.id == item.id }
            opened[item.path] = nil
            let markup = markups.removeValue(forKey: item.path)
            selection.forget(item.id)
            await markup?.discard()
            do {
                try await client.deleteAsset(id: item.id)
            } catch {
                failure = KnowledgeCopy.deleteFailed
                await reload()
            }
        }
    }
#endif
