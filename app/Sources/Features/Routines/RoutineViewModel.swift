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
    var shownRuns: [RoutineRun] { showsAll ? runs.items : Array(runs.items.prefix(Self.preview)) }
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
            failure = nil
        } catch let error as ClientError where error.code == .notFound {
            (routine, failure) = (nil, nil)
        } catch {
            failure = RoutinesCopy.loadFailed
        }
        isOpening = false
    }
}
