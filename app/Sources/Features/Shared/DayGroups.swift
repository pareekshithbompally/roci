import Foundation

/// Items under when they are from (Today, Yesterday, the last week, the last month, then months): every dated list
/// groups with it, and its rows say theirs with `SharedCopy.when`.
public struct DayGroup<Item: Sendable>: Identifiable, Sendable {
    public let title: String
    public let items: [Item]
    public var id: String { title }

    /// `items` grouped by the date `date` gives each, newest first.
    public static func group(
        _ items: [Item], by date: (Item) -> Date, now: Date = .now,
        calendar: Calendar = .current
    ) -> [DayGroup] {
        let sorted = items.sorted { date($0) > date($1) }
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
        let days = calendar.dateComponents(
            [.day], from: calendar.startOfDay(for: date), to: calendar.startOfDay(for: now)
        ).day
        switch days ?? .zero {
        case ...0: return SharedCopy.today
        case 1: return SharedCopy.yesterday
        case ...7: return SharedCopy.lastWeek
        case ...30: return SharedCopy.lastMonth
        default:
            let sameYear = calendar.isDate(date, equalTo: now, toGranularity: .year)
            let style = Date.FormatStyle(calendar: calendar).month(.wide)
            return date.formatted(sameYear ? style : style.year())
        }
    }
}
