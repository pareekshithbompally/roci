import Client
import Foundation
import Observation
import UI

/// Upcoming (docs/plans/calendar.md): the week (one day when compact) from Rust, read again on every change it hears of.
@Observable @MainActor
public final class CalendarViewModel {
    /// What the screen shows instead of the grid, when it can't show it.
    public enum Blocked: Equatable, Sendable {
        /// `needsAccess`: never asked (Allow shows macOS's prompt); `accessDenied`: turned off in System Settings.
        case integrationOff, needsAccess, accessDenied, readFailed
    }

    private let client: any BackendClient
    private let system: any SystemServices
    private var calendar: Calendar { .autoupdatingCurrent }
    /// A day in the span shown; it follows today across midnight and wake until the user picks another.
    public private(set) var anchor = Date()
    private var picked = false
    /// One day instead of the week (a narrow window, iPhone).
    public var isCompact = false {
        didSet { if isCompact != oldValue { Task { await reload() } } }
    }
    public private(set) var week: UpcomingWeek?
    public private(set) var blocked: Blocked?
    /// Calendars switched off in the filter menu, by name (for this session, as Mail's filters).
    public var hiddenCalendars: Set<String> = []
    /// The event whose popover is open.
    public var selection: String? {
        didSet { if selection != oldValue { Task { await readBriefs() } } }
    }
    /// Who the open event is with, as far as Roci knows them.
    public private(set) var briefs: [PersonBrief] = []
    private var listening: Task<Void, Never>?
    /// Wakes the read when Rust said an offer opens or closes (a one-off wait, rescheduled with each read).
    private var nextChange: Task<Void, Never>?
    /// Bumped by every read, so one that answers late for an older span is dropped.
    private var generation = 0

    public init(client: any BackendClient, system: any SystemServices) {
        self.client = client
        self.system = system
    }

    /// The days shown, each at its start.
    public var days: [Date] {
        let start = calendar.startOfDay(for: anchor)
        guard !isCompact, let week = calendar.dateInterval(of: .weekOfYear, for: anchor) else { return [start] }
        return (0..<calendar.weekdaySymbols.count).compactMap {
            calendar.date(byAdding: .day, value: $0, to: week.start)
        }
    }

    /// Today isn't on screen: Today is offered.
    public var showsToday: Bool { !days.contains { calendar.isDateInToday($0) } }

    /// The calendars this span has events in, by name with their colour, for the filter menu.
    public var calendars: [(name: String, color: String?)] {
        var seen: Set<String> = []
        return (week?.events ?? []).compactMap { upcoming in
            let name = upcoming.event.calendarName
            return seen.insert(name).inserted ? (name, upcoming.event.calendarColor) : nil
        }
    }

    /// The events shown: the span's, without the hidden calendars'.
    public var shown: [UpcomingEvent] {
        (week?.events ?? []).filter { !hiddenCalendars.contains($0.event.calendarName) }
    }

    public func upcoming(_ id: String) -> UpcomingEvent? { week?.events.first { $0.id == id } }

    /// Reads the span, then reads it again on each change: calendar, recording, meeting, Calendar switch, lead time.
    public func load() async {
        await reload()
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                switch event {
                case .calendarChanged, .recordingStarted, .recordingStopped, .meetingDeleted,
                    .settingChanged(.calendarIntegration), .settingChanged(.notifications):
                    await self?.reload()
                default: break
                }
            }
        }
    }

    func reload() async {
        if !picked { anchor = Date() }
        generation += 1
        let current = generation
        let span = days
        guard let start = span.first, let last = span.last,
            let end = calendar.date(byAdding: .day, value: 1, to: last)
        else { return }
        do {
            let read = try await client.listUpcoming(start: start, end: end)
            guard current == generation else { return }
            week = read
            blocked = read.enabled ? nil : .integrationOff
            schedule(read.nextChangeAt)
        } catch {
            guard current == generation else { return }
            blocked =
                switch await system.access(.calendars) {
                case .allowed: .readFailed
                case .askable: .needsAccess
                default: .accessDenied
                }
        }
    }

    private func readBriefs() async {
        briefs = []
        guard let id = selection, let event = upcoming(id)?.event else { return }
        let read = (try? await client.prepareMeeting(for: event)) ?? []
        if selection == id { briefs = read }
    }

    /// Reads again when an offer next opens or closes.
    private func schedule(_ at: Date?) {
        nextChange?.cancel()
        guard let at else { return }
        nextChange = Task { [weak self] in
            try? await Task.sleep(for: .seconds(max(at.timeIntervalSinceNow, 0)))
            guard !Task.isCancelled else { return }
            await self?.reload()
        }
    }

    /// ‹ and ›: the previous or next span (a week, or a day when compact).
    public func move(_ step: Int) {
        let unit: Calendar.Component = isCompact ? .day : .weekOfYear
        go(to: calendar.date(byAdding: unit, value: step, to: anchor) ?? anchor)
    }

    /// Today: back to today's span, following today again.
    public func goToToday() {
        picked = false
        Task { await reload() }
    }

    /// The date picker: the span holding `date`.
    public func go(to date: Date) {
        picked = !calendar.isDateInToday(date)
        anchor = date
        selection = nil
        Task { await reload() }
    }

    public func setCalendar(_ name: String, shown: Bool) {
        if shown { hiddenCalendars.remove(name) } else { hiddenCalendars.insert(name) }
    }

    public func openSystemSettings() {
        system.openSettings(.calendars)
    }

    /// Shows macOS's calendar prompt (macOS lists the app in Privacy only once it has asked), then reads again.
    public func allowAccess() async {
        _ = await system.requestAccess(.calendars)
        await reload()
    }

    /// Back in the app: a permission changed in System Settings meanwhile shows at once.
    public func refreshIfBlocked() async {
        if blocked != nil { await reload() }
    }

    /// Opens a call link in its app (Zoom, Meet in the browser).
    public func join(_ event: CalendarEvent) {
        if let link = event.meetingUrl.flatMap(URL.init(string:)) { system.open(link) }
    }
}
