import SwiftUI

/// One event on a `WeekGrid`: what it's called, when, its calendar's colour, and whether it's marked (recorded).
public struct WeekGridItem: Identifiable, Hashable, Sendable {
    public let id: String
    public let title: String
    public let start: Date
    public let end: Date
    public let isAllDay: Bool
    public let tint: Color
    /// Drawn with a link symbol: something of the app's belongs to it (a recorded meeting).
    public let isMarked: Bool

    public init(
        id: String, title: String, start: Date, end: Date, isAllDay: Bool, tint: Color, isMarked: Bool = false
    ) {
        self.id = id
        self.title = title
        self.start = start
        self.end = end
        self.isAllDay = isAllDay
        self.tint = tint
        self.isMarked = isMarked
    }
}

/// Days of events as Calendar draws them (week number, all-day strip, hours, now line, overlaps side by side).
public struct WeekGrid<Detail: View>: View {
    private let days: [Date]
    private let items: [WeekGridItem]
    @Binding private var selection: String?
    private let detail: (WeekGridItem) -> Detail
    @Environment(\.calendar) private var calendar

    /// `days`: each day's start, in order (seven for a week, one on a narrow width).
    public init(
        days: [Date], items: [WeekGridItem], selection: Binding<String?>,
        @ViewBuilder detail: @escaping (WeekGridItem) -> Detail
    ) {
        self.days = days
        self.items = items
        _selection = selection
        self.detail = detail
    }

    public var body: some View {
        VStack(spacing: .zero) {
            header
            if items.contains(where: \.isAllDay) { allDayStrip }
            Divider()
            hours
        }
    }

    // MARK: Header

    private var header: some View {
        HStack(spacing: .zero) {
            Text(weekLabel)
                .font(Typography.caption)
                .foregroundStyle(Palette.tertiaryText)
                .frame(width: Layout.weekGutter, alignment: .trailing)
                .padding(.trailing, Spacing.small)
            ForEach(days, id: \.self) { day in
                dayHeader(day).frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .padding(.vertical, Spacing.small)
    }

    /// "W50", by the system's first weekday and first-week rule.
    private var weekLabel: String {
        guard let first = days.first else { return "" }
        return String(localized: "W\(calendar.component(.weekOfYear, from: first))")
    }

    private func dayHeader(_ day: Date) -> some View {
        let isToday = calendar.isDateInToday(day)
        return HStack(spacing: Spacing.xSmall) {
            Text(day.formatted(.dateTime.weekday(.abbreviated))).foregroundStyle(Palette.secondaryText)
            Text(day.formatted(.dateTime.day()))
                .font(Typography.section)
                .foregroundStyle(isToday ? Palette.onAccent : Palette.primaryText)
                .padding(.horizontal, isToday ? Spacing.compact : .zero)
                .background { if isToday { Capsule().fill(Palette.today) } }
        }
        .font(Typography.body)
        .padding(.horizontal, Spacing.small)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isToday ? .isSelected : [])
    }

    // MARK: All-day

    private var allDayStrip: some View {
        HStack(alignment: .top, spacing: .zero) {
            Text("all-day")
                .font(Typography.caption)
                .foregroundStyle(Palette.tertiaryText)
                .frame(width: Layout.weekGutter, alignment: .trailing)
                .padding(.trailing, Spacing.small)
            ForEach(days, id: \.self) { day in
                VStack(alignment: .leading, spacing: Spacing.hairline) {
                    ForEach(items.filter { $0.isAllDay && covers($0, day) }) { item in
                        block(item, compact: true).frame(height: Layout.weekAllDayRow)
                    }
                }
                .padding(Spacing.hairline)
                .frame(maxWidth: .infinity, alignment: .topLeading)
                .overlay(alignment: .leading) { Divider() }
            }
        }
    }

    // MARK: Hours

    private var hours: some View {
        ScrollViewReader { scroll in
            ScrollView {
                ZStack(alignment: .topLeading) {
                    hourRows
                    HStack(spacing: .zero) {
                        Color.clear.frame(width: Layout.weekGutter + Spacing.small)
                        ForEach(days, id: \.self) { day in
                            dayColumn(day).overlay(alignment: .leading) { Divider() }
                        }
                    }
                    nowLine
                }
                .frame(height: Layout.weekHour * CGFloat(WeekGridLayout.hoursInDay))
            }
            .onAppear { scroll.scrollTo(openingHour, anchor: .top) }
        }
    }

    /// The hour it opens on: just before now when today is shown, else just before the first timed event.
    private var openingHour: Int {
        let now = Date()
        let showsToday = days.contains { calendar.isDate($0, inSameDayAs: now) }
        let start = showsToday ? now : items.filter { !$0.isAllDay }.map(\.start).min()
        return max((start.map { calendar.component(.hour, from: $0) } ?? 0) - 1, 0)
    }

    /// Each hour's label and line; each row is a scroll target by its hour.
    private var hourRows: some View {
        VStack(spacing: .zero) {
            ForEach(0..<WeekGridLayout.hoursInDay, id: \.self) { hour in
                HStack(alignment: .top, spacing: Spacing.small) {
                    Text(hourLabel(hour))
                        .font(Typography.caption)
                        .foregroundStyle(Palette.tertiaryText)
                        .frame(width: Layout.weekGutter, alignment: .trailing)
                        .offset(y: -Spacing.compact)
                        .opacity(hour == 0 ? 0 : 1)
                    VStack { Divider() }
                }
                .frame(height: Layout.weekHour, alignment: .top)
                .id(hour)
            }
        }
    }

    /// "9 AM" or "09", as the system writes hours.
    private func hourLabel(_ hour: Int) -> String {
        let anyDay = calendar.startOfDay(for: Date())
        let date = calendar.date(byAdding: .hour, value: hour, to: anyDay) ?? anyDay
        return date.formatted(.dateTime.hour())
    }

    private func dayColumn(_ day: Date) -> some View {
        let placed = WeekGridLayout.place(items.filter { !$0.isAllDay && covers($0, day) }, on: day, in: calendar)
        return GeometryReader { geometry in
            ForEach(placed) { slot in
                let width = geometry.size.width / CGFloat(slot.lanes)
                block(slot.item, compact: slot.height < Layout.weekEventMinHeight * 2)
                    .frame(width: max(width - Spacing.hairline, 0), height: max(slot.height, Layout.weekEventMinHeight))
                    .offset(x: width * CGFloat(slot.lane), y: slot.top)
            }
        }
        .frame(maxWidth: .infinity)
    }

    /// The current time: a line across the week, solid across today, refreshed each minute by the system.
    private var nowLine: some View {
        TimelineView(.everyMinute) { context in
            if let today = days.firstIndex(where: { calendar.isDate($0, inSameDayAs: context.date) }) {
                let top = WeekGridLayout.offset(of: context.date, on: days[today], in: calendar)
                GeometryReader { geometry in
                    let columns = geometry.size.width - Layout.weekGutter - Spacing.small
                    let column = columns / CGFloat(days.count)
                    Rectangle()
                        .fill(Palette.today.opacity(Palette.nowAcrossWeek))
                        .frame(width: columns, height: Spacing.pixel)
                        .offset(x: Layout.weekGutter + Spacing.small, y: top)
                    Rectangle()
                        .fill(Palette.today)
                        .frame(width: column, height: Spacing.hairline)
                        .offset(x: Layout.weekGutter + Spacing.small + column * CGFloat(today), y: top)
                }
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            }
        }
    }

    // MARK: Events

    private func block(_ item: WeekGridItem, compact: Bool) -> some View {
        let isOpen = selection == item.id
        return Button {
            selection = item.id
        } label: {
            EventBlock(item: item, compact: compact, isOpen: isOpen)
        }
        .buttonStyle(.plain)
        .detailsPopover(
            isPresented: Binding(
                get: { selection == item.id }, set: { if !$0, selection == item.id { selection = nil } })
        ) {
            detail(item)
        }
    }

    private func covers(_ item: WeekGridItem, _ day: Date) -> Bool {
        guard let next = calendar.date(byAdding: .day, value: 1, to: day) else { return false }
        return item.start < next && item.end > day
    }
}

/// One event's block: a ground in its calendar's colour with a solid edge, its title, and its time when it fits.
struct EventBlock: View {
    let item: WeekGridItem
    let compact: Bool
    let isOpen: Bool

    var body: some View {
        HStack(alignment: .top, spacing: Spacing.xSmall) {
            VStack(alignment: .leading, spacing: .zero) {
                HStack(spacing: Spacing.xSmall) {
                    Text(item.title).font(Typography.captionStrong).lineLimit(compact ? 1 : 2)
                    if item.isMarked {
                        Image(systemName: "link").font(Typography.caption).accessibilityLabel(Text("Recorded"))
                    }
                }
                if !compact && !item.isAllDay {
                    Text(item.start.formatted(date: .omitted, time: .shortened))
                        .font(Typography.caption)
                        .foregroundStyle(Palette.secondaryText)
                }
            }
            Spacer(minLength: .zero)
        }
        .foregroundStyle(Palette.primaryText)
        .padding(.horizontal, Spacing.compact)
        .padding(.vertical, Spacing.hairline)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(
            item.tint.opacity(isOpen ? Palette.eventFillSelected : Palette.eventFill),
            in: .rect(cornerRadius: Radius.small)
        )
        .overlay(alignment: .leading) {
            UnevenRoundedRectangle(topLeadingRadius: Radius.small, bottomLeadingRadius: Radius.small)
                .fill(item.tint)
                .frame(width: Layout.weekEventEdge)
        }
        .contentShape(.rect)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(
            Text("\(item.title), \(item.start.formatted(date: .omitted, time: .shortened))"))
    }
}

/// Where a day's timed events go: their top and height by the clock, and side-by-side lanes where they overlap.
enum WeekGridLayout {
    static let hoursInDay = 24
    private static let secondsInHour: TimeInterval = 3600

    struct Slot: Identifiable {
        let item: WeekGridItem
        let top: CGFloat
        let height: CGFloat
        let lane: Int
        let lanes: Int
        var id: String { item.id }
    }

    /// A time's distance from the top of `day`'s column.
    static func offset(of date: Date, on day: Date, in calendar: Calendar) -> CGFloat {
        CGFloat(date.timeIntervalSince(day) / secondsInHour) * Layout.weekHour
    }

    /// `items` on `day` (cut to the day), each in the first free lane of its run of overlapping events.
    static func place(_ items: [WeekGridItem], on day: Date, in calendar: Calendar) -> [Slot] {
        let dayEnd = calendar.date(byAdding: .day, value: 1, to: day) ?? day
        let sorted = items.sorted { ($0.start, $1.end) < ($1.start, $0.end) }
        var slots: [Slot] = []
        var run: [(item: WeekGridItem, lane: Int)] = []
        var runEnd = Date.distantPast
        var laneEnds: [Date] = []

        func closeRun() {
            let lanes = max(laneEnds.count, 1)
            for entry in run {
                let start = max(entry.item.start, day)
                let end = min(entry.item.end, dayEnd)
                slots.append(
                    Slot(
                        item: entry.item, top: offset(of: start, on: day, in: calendar),
                        height: offset(of: end, on: day, in: calendar) - offset(of: start, on: day, in: calendar),
                        lane: entry.lane, lanes: lanes))
            }
            run = []
            laneEnds = []
        }

        for item in sorted {
            if item.start >= runEnd { closeRun() }
            let lane = laneEnds.firstIndex { $0 <= item.start } ?? laneEnds.count
            if lane == laneEnds.count { laneEnds.append(item.end) } else { laneEnds[lane] = item.end }
            run.append((item, lane))
            runEnd = max(runEnd, item.end)
        }
        closeRun()
        return slots
    }
}

#Preview("Week grid", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    @Previewable @State var selection: String?
    let calendar = Calendar.current
    let fixed = calendar.date(from: DateComponents(year: 2026, month: 1, day: 5)) ?? .distantPast
    let monday = calendar.dateInterval(of: .weekOfYear, for: fixed)?.start ?? fixed
    let days = (0..<7).compactMap { calendar.date(byAdding: .day, value: $0, to: monday) }
    let at = { (day: Int, hour: Double) in days[day].addingTimeInterval(hour * 60 * 60) }
    WeekGrid(
        days: days,
        items: [
            WeekGridItem(
                id: "a", title: "Standup", start: at(0, 9), end: at(0, 9.5), isAllDay: false, tint: Palette.info),
            WeekGridItem(
                id: "b", title: "Vendor demo", start: at(2, 11), end: at(2, 12), isAllDay: false, tint: Palette.accent,
                isMarked: true),
            WeekGridItem(
                id: "c", title: "Design crit", start: at(2, 11.5), end: at(2, 12.5), isAllDay: false,
                tint: Palette.warning),
            WeekGridItem(
                id: "d", title: "Offsite", start: days[3], end: days[5], isAllDay: true, tint: Palette.success),
        ],
        selection: $selection
    ) { item in
        Text(item.title).padding()
    }
    .background(Palette.page)
}
