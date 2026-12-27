import Client
import Foundation
import UI

/// A chat's artifacts and the one on screen: the one holder of them, for the reply's cards, the pane and the page.
@Observable @MainActor
public final class ArtifactViewModel {
    public enum Mode: CaseIterable {
        case preview, code
    }

    /// An artifact's title and tags, as the Edit Details sheet edits them.
    public struct Details: Identifiable, Equatable {
        public let id: String
        public var title: String
        public var tags: String
    }

    /// Unsaved edits: the text, and the saved page and version they were started from.
    private struct Draft {
        let text: String
        let origin: String
        let base: Int
    }

    private let client: any BackendClient
    private var chatId: String?
    /// The chat's artifacts, oldest first; on the full page, the one opened by its path alone.
    public private(set) var list: [Artifact] = []
    public private(set) var selectedId: String?
    /// The shown artifact's page as it is saved.
    public private(set) var page: ArtifactDetail?
    public var mode = Mode.preview
    /// The Code tab's text, and the saved page and version it was started from.
    public var draft = ""
    private var draftOrigin = ""
    private var draftBase = 0
    /// Edits left unsaved on an artifact no longer shown, by its id: they are there again when it is.
    private var setAside: [String: Draft] = [:]
    /// Why a Save was refused: the artifact changed since the draft was started.
    public private(set) var refusal: String?
    public private(set) var failure: String?
    /// Rises to load the page afresh (Reload).
    public private(set) var reloads = 0
    /// Rises when a reply under way makes an artifact: the chat page opens the pane on it.
    public private(set) var arrivals = 0
    /// Read at least once: an empty list now means there is none.
    public private(set) var isLoaded = false
    public var editing: Details?
    public var exporting: TextFile?
    public var deleting: Artifact?

    public init(client: any BackendClient) {
        self.client = client
    }

    public var selected: Artifact? { list.first { $0.id == selectedId } }
    public var isDirty: Bool { draft != draftOrigin }

    /// The artifact a reply's card shows, by its app path; nil until read, or once deleted.
    public func artifact(path: String) -> Artifact? { list.first { $0.path == path } }

    /// Gives the page a bundled file it loads, by name.
    public var runtimeFile: @Sendable (String) async -> Data? {
        { [client] name in await client.artifactRuntimeFile(name: name) }
    }

    // MARK: Reading

    /// Reads the artifacts of chat `chatId`, as it opens and each time it is saved.
    public func open(chatId: String?) async {
        self.chatId = chatId
        await reload()
    }

    /// Opens the artifact at app path `path` alone (the full page), nothing kept of the one opened before.
    public func open(path: String) async {
        selectedId = nil
        page = nil
        mode = .preview
        isLoaded = false
        let found = try? await client.findArtifact(path: path)
        list = found.map { [$0] } ?? []
        await reload()
    }

    /// Takes the artifact a reply's card shows; one made by a reply under way (`isNew`) is shown at once,
    /// unless code is being edited.
    public func add(path: String, isNew: Bool) async {
        guard artifact(path: path) == nil, let found = try? await client.findArtifact(path: path),
            artifact(path: path) == nil
        else { return }
        list.append(found)
        guard isNew, !isDirty else { return }
        await select(found.id)
        mode = .preview
        arrivals += 1
    }

    /// Follows changes to artifacts when no chat does it (the full page).
    public func follow() async {
        for await event in client.events() { receive(event) }
    }

    public func receive(_ event: AppEvent) {
        if case .assetsChanged(kind: "artifact") = event { Task { await reload() } }
    }

    /// Reads the list again: the chat's, and any just made that the chat hasn't saved as its own yet.
    private func reload() async {
        let known = list
        var fresh = await chatArtifacts()
        for artifact in known where !fresh.contains(where: { $0.id == artifact.id }) {
            if let found = try? await client.findArtifact(path: artifact.path) { fresh.append(found) }
        }
        // One a reply added while this read was under way stays.
        let read = known + fresh
        fresh += list.filter { added in !read.contains { $0.id == added.id } }
        list = fresh.sorted { ($0.createdAt, $0.id) < ($1.createdAt, $1.id) }
        isLoaded = true
        if selected == nil { selectedId = list.last?.id }
        if selected?.version != page?.artifact.version || selectedId != page?.artifact.id { await readPage() }
    }

    private func chatArtifacts() async -> [Artifact] {
        guard let chatId else { return [] }
        return (try? await client.listChatArtifacts(chatId: chatId)) ?? []
    }

    /// Reads the shown artifact's page; a draft with edits stays, so they are never lost to a change elsewhere.
    private func readPage() async {
        guard let id = selectedId, let read = try? await client.getArtifact(id: id), id == selectedId else {
            if selected == nil { page = nil }
            return
        }
        let isOther = page?.artifact.id != id
        page = read
        if isOther, let draft = setAside.removeValue(forKey: id) {
            self.draft = draft.text
            draftOrigin = draft.origin
            draftBase = draft.base
            refusal = nil
        } else if isOther || !isDirty {
            startDraft()
        }
    }

    /// Starts the Code tab's text from the saved page.
    private func startDraft() {
        draft = page?.content ?? ""
        draftOrigin = draft
        draftBase = page?.artifact.version ?? 0
        refusal = nil
    }

    // MARK: Acting

    public func select(_ id: String) async {
        guard id != selectedId || page == nil else { return }
        if let shown = selectedId, isDirty {
            setAside[shown] = Draft(text: draft, origin: draftOrigin, base: draftBase)
        }
        selectedId = id
        failure = nil
        await readPage()
    }

    public func select(path: String) async {
        if let artifact = artifact(path: path) { await select(artifact.id) }
    }

    public func reloadPage() {
        reloads += 1
    }

    /// Saves the Code tab's text as the next version; refused when the artifact changed since it was started.
    public func save() async {
        guard let id = selectedId, isDirty else { return }
        let saving = draft
        await run {
            let saved = try await self.client.saveArtifact(id: id, basedOn: self.draftBase, content: saving)
            self.draftOrigin = saving
            self.draftBase = saved.version
            await self.readPage()
        }
    }

    /// Drops the draft for the page as it is now, after a refused Save.
    public func loadCurrent() {
        startDraft()
    }

    /// Makes an earlier page the current one; the page it replaces is kept.
    public func restore(version: Int) async {
        guard let artifact = page?.artifact else { return }
        await run {
            _ = try await self.client.restoreArtifact(id: artifact.id, basedOn: artifact.version, version: version)
            await self.readPage()
        }
    }

    public func editDetails() {
        guard let artifact = selected else { return }
        editing = Details(id: artifact.id, title: artifact.title, tags: artifact.tags.joined(separator: ", "))
    }

    public func saveDetails(_ details: Details) async {
        await run {
            try await self.client.setArtifactTitle(id: details.id, title: details.title)
            let tags = details.tags.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
            try await self.client.setArtifactTags(id: details.id, tags: tags.filter { !$0.isEmpty })
            self.editing = nil
        }
    }

    /// Hands the page, its libraries written into it, to the save panel.
    public func export() async {
        guard let id = selectedId else { return }
        await run { self.exporting = TextFile(try await self.client.exportArtifact(id: id), contentType: .html) }
    }

    public func delete(_ artifact: Artifact) async {
        await run {
            try await self.client.deleteAsset(id: artifact.id)
            self.setAside[artifact.id] = nil
        }
    }

    /// Runs one change: a refused Save says so, anything else that fails shows the one failure line.
    private func run(_ change: () async throws -> Void) async {
        failure = nil
        do {
            try await change()
        } catch let error as ClientError where error.code == .artifactChanged {
            refusal = error.text
        } catch let error as ClientError {
            failure = error.text
        } catch {
            failure = ArtifactCopy.failed
        }
    }
}
