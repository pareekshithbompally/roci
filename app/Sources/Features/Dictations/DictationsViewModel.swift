import Client
import Foundation
import Observation

/// Dictations (P430–P436): every dictation kept, newest first under its day, filtered by the toolbar's search, one open
/// in place at a time. A notice about a dictation that couldn't be pasted opens it here (`reveal`).
@Observable @MainActor
public final class DictationsViewModel {
    /// A day's dictations, newest first.
    public struct Day: Identifiable, Sendable {
        public let title: String
        public let items: [Dictation]
        public var id: String { title }
    }

    /// The most the screen loads (P436).
    static let limit = 500

    private let client: any BackendClient
    public private(set) var all: [Dictation] = []
    public var query = ""
    /// The row the keys act on, and the one open in place (at most one).
    public private(set) var selectedId: String?
    public private(set) var openId: String?
    public private(set) var isLoading = true
    /// The last failed action, over the list.
    public var failure: String?
    /// Asked before it's deleted.
    public var deleting: Dictation?
    private var listening: Task<Void, Never>?

    public init(client: any BackendClient) {
        self.client = client
    }

    public var hasAny: Bool { !all.isEmpty }

    /// The dictations the search matches.
    public var shown: [Dictation] {
        let query = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return query.isEmpty ? all : all.filter { $0.text.localizedStandardContains(query) }
    }

    public var days: [Day] { Self.days(shown, now: .now, calendar: .current) }

    /// Loads the dictations, then follows the ones made after.
    public func load() async {
        await reload()
        isLoading = false
        guard listening == nil else { return }
        let events = client.events()
        listening = Task { [weak self] in
            for await event in events {
                // A dictation that ended with words was kept: it joins the list.
                if case .dictationEnded(_, let ending, _, _) = event, ending == .box || ending == .send {
                    await self?.reload()
                }
            }
        }
    }

    private func reload() async {
        guard let page = try? await client.listDictations(limit: Self.limit, offset: nil) else { return }
        all = page.items.sorted { $0.createdAt > $1.createdAt }
    }

    /// A click: selects `id` and opens it, or closes it when it's open.
    public func toggle(_ id: String) {
        selectedId = id
        openId = openId == id ? nil : id
    }

    /// Return: opens the selected row, or closes it.
    public func toggleSelected() {
        if let selectedId { toggle(selectedId) }
    }

    /// Opens `id`, from outside the screen (a notice's link), clearing a search that would hide it.
    public func reveal(_ id: String) {
        query = ""
        selectedId = id
        openId = id
    }

    /// Selects the next (`step` 1) or previous (-1) row shown, or the first when none is; an open row moves with it.
    public func move(_ step: Int) {
        let ids = shown.map(\.id)
        guard !ids.isEmpty else { return }
        let next = selectedId.flatMap { ids.firstIndex(of: $0) }.map { ids[min(max($0 + step, 0), ids.count - 1)] }
        let wasOpen = openId != nil
        selectedId = next ?? ids.first
        if wasOpen { openId = selectedId }
    }

    public var selected: Dictation? { all.first { $0.id == selectedId } }

    /// Deletes the dictation asked about; it comes back, with a note, when that fails (P435).
    public func confirmDelete() async {
        guard let dictation = deleting else { return }
        deleting = nil
        all.removeAll { $0.id == dictation.id }
        if openId == dictation.id { openId = nil }
        if selectedId == dictation.id { selectedId = nil }
        do {
            try await client.deleteDictation(id: dictation.id)
        } catch {
            all = (all + [dictation]).sorted { $0.createdAt > $1.createdAt }
            failure = DictationsCopy.deleteFailed
        }
    }

    /// `items` under Today, Yesterday, then their dates, newest first (P430).
    static func days(_ items: [Dictation], now: Date, calendar: Calendar) -> [Day] {
        let sorted = items.sorted { $0.createdAt > $1.createdAt }
        var days: [Day] = []
        for item in sorted {
            let title = dayTitle(item.createdAt, now: now, calendar: calendar)
            if let last = days.last, last.title == title {
                days[days.count - 1] = Day(title: title, items: last.items + [item])
            } else {
                days.append(Day(title: title, items: [item]))
            }
        }
        return days
    }

    private static func dayTitle(_ date: Date, now: Date, calendar: Calendar) -> String {
        if calendar.isDate(date, inSameDayAs: now) { return DictationsCopy.today }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: now),
            calendar.isDate(date, inSameDayAs: yesterday)
        {
            return DictationsCopy.yesterday
        }
        let sameYear = calendar.isDate(date, equalTo: now, toGranularity: .year)
        let style = Date.FormatStyle(calendar: calendar).weekday(.wide).day().month(.wide)
        return date.formatted(sameYear ? style : style.year())
    }
}
