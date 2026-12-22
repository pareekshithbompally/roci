import Client
import Foundation
import Observation
import UI

/// Agenda › Overview: Rust's sections for today and the week, kept current from launch (the sidebar shows its count).
@Observable @MainActor
public final class OverviewViewModel {
    /// Rows a section shows before its tab takes over.
    static let preview = 5

    private let client: any BackendClient
    /// Nil until it is read.
    public private(set) var overview: Overview?
    public var failure: String?
    /// Nothing read yet: the page has nothing to show.
    public private(set) var isOpening = true
    /// Its to-dos' actions and the ＋ form; the rows are the page's own.
    let todos: TodosViewModel
    /// Reads again when Rust said a meeting's offer opens or closes, or one ends.
    private let nextChange = NextDeadline()

    public init(client: any BackendClient) {
        self.client = client
        todos = TodosViewModel(client: client)
    }

    /// What needs the user: the subtitle's and the sidebar's count.
    public var needsYou: Int { overview?.needsYou ?? 0 }

    /// Read now, then once for each burst of changes (the day turning is a calendar change).
    public func follow() async {
        let changes = client.changes { $0.changesEntities || $0.changesCalendar || $0.changesRoutines }
        await reload()
        for await _ in changes {
            await reload()
            try? await Task.sleep(for: Motion.saveDebounce)
        }
        nextChange.cancel()
    }

    func reload() async {
        do {
            let read = try await client.getOverview()
            overview = read
            failure = nil
            nextChange.schedule(read.nextChangeAt) { [weak self] in await self?.reload() }
        } catch {
            failure = AgendaCopy.loadFailed
        }
        isOpening = false
    }

    /// The week's meetings under their days, soonest first.
    var thisWeek: [DayGroup<UpcomingEvent>] {
        DayGroup.group(overview?.thisWeek ?? [], by: { $0.event.start }, soonestFirst: true)
    }

    /// Why the meetings aren't here, when they aren't (the Calendar tab says what to do).
    var calendarNote: String? {
        switch overview?.calendar {
        case .off: CalendarCopy.offTitle
        case .unread: AgendaCopy.calendarUnread
        case .shown, nil: nil
        }
    }

    /// Nothing to show at all.
    var isClear: Bool {
        guard let overview, calendarNote == nil else { return false }
        return overview.needsYou == 0 && overview.results.isEmpty && overview.next == nil && overview.dueToday.isEmpty
            && overview.laterToday.isEmpty && overview.thisWeek.isEmpty && overview.waiting.isEmpty
            && overview.discussed.isEmpty
    }
}
