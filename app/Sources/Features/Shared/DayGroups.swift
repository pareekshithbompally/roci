import Foundation

/// Items under their day (Today, Yesterday, then dates): every screen that lists by day groups with it.
public struct DayGroup<Item: Sendable>: Identifiable, Sendable {
    public let title: String
    public let items: [Item]
    public var id: String { title }

    /// `items` grouped by the day `date` gives each, newest first, or soonest first for what is to come.
    public static func group(
        _ items: [Item], by date: (Item) -> Date, soonestFirst: Bool = false, now: Date = .now,
        calendar: Calendar = .current
    ) -> [DayGroup] {
        let sorted = items.sorted { soonestFirst ? date($0) < date($1) : date($0) > date($1) }
        var groups: [DayGroup] = []
        for item in sorted {
            let title = title(of: date(item), now: now, calendar: calendar)
            if let last = groups.last, last.title == title {
                groups[groups.count - 1] = DayGroup(title: title, items: last.items + [item])
            } else {
                groups.append(DayGroup(title: title, items: [item]))
            }
        }
        return groups
    }

    private static func title(of date: Date, now: Date, calendar: Calendar) -> String {
        if calendar.isDate(date, inSameDayAs: now) { return SharedCopy.today }
        if let yesterday = calendar.date(byAdding: .day, value: -1, to: now),
            calendar.isDate(date, inSameDayAs: yesterday)
        {
            return SharedCopy.yesterday
        }
        let sameYear = calendar.isDate(date, equalTo: now, toGranularity: .year)
        let style = Date.FormatStyle(calendar: calendar).weekday(.wide).day().month(.wide)
        return date.formatted(sameYear ? style : style.year())
    }
}
