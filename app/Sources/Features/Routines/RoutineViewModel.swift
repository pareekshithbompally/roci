import Client
import Foundation
import Observation
import UI

/// One routine's page: what it does and its runs, read again as they change.
@Observable @MainActor
public final class RoutineViewModel {
    /// Runs shown before All.
    static let preview = 5

    public let id: String
    private let client: any BackendClient
    /// Nil until it is read, or once it was deleted.
    public private(set) var routine: Routine?
    private let runs: PagedList<RoutineRun, ItemCursor, Int>
    /// Every run shows, a page at a time.
    var showsAll = false
    public private(set) var failure: String?
    /// Nothing read yet: the page has nothing to show.
    public private(set) var isOpening = true

    public init(client: any BackendClient, id: String) {
        self.client = client
        self.id = id
        runs = PagedList(failure: RoutinesCopy.loadFailed) { before, limit in
            let page = try await client.listRuns(routineId: id, before: before, limit: limit)
            return .init(items: page.runs, next: page.next, summary: page.total)
        }
    }

    public var title: String { routine?.name ?? RoutinesCopy.title }
    var isGone: Bool { routine == nil && !isOpening && failure == nil }
    /// The newest run, on its own card, unless it went wrong: then what to do about it stands there.
    var latest: RoutineRun? { needsFixing ? nil : runs.items.first }
    /// Something stops it, or its last run failed.
    var needsFixing: Bool { routine?.missing.isEmpty == false || runs.items.first?.status == .failed }
    /// The runs under the card.
    var listedRuns: [RoutineRun] {
        let listed = latest == nil ? runs.items : Array(runs.items.dropFirst())
        return showsAll ? listed : Array(listed.prefix(Self.preview))
    }
    var listedCount: Int { runCount - (latest == nil ? 0 : 1) }
    var runCount: Int { runs.summary ?? 0 }
    var paging: Paging? { showsAll ? runs.paging() : nil }

    /// Keeps the page current while it shows.
    func follow() async {
        let changes = client.changes(\.changesRoutines)
        await reload()
        for await _ in changes {
            await reload()
            try? await Task.sleep(for: Motion.saveDebounce)
        }
    }

    func reload() async {
        do {
            routine = try await client.getRoutine(id: id)
            await runs.refresh()
            // Unread runs are a failure to show, never "No Runs Yet".
            failure = if case .failed(let problem) = runs.phase() { problem } else { nil }
        } catch let error as ClientError where error.code == .notFound {
            (routine, failure) = (nil, nil)
        } catch {
            failure = RoutinesCopy.loadFailed
        }
        isOpening = false
    }
}
