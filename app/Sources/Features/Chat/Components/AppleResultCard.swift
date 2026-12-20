import Client
import SwiftUI
import UI

/// What a tool did in Notes or Calendar, under its step in the reply.
struct AppleResultCard: View {
    let result: AppleResult
    /// Asks the chat for something more, as the person's next message.
    let onAsk: (String) -> Void
    @Environment(\.appleApps) private var apps
    @Environment(\.openDestination) private var openDestination
    @Environment(\.calendar) private var calendar

    var body: some View {
        switch result {
        case .noteSaved(let id, let title):
            ActionCard(
                title, glyph: apps.glyph(.notes), outcome: .done(String(localized: "Saved to Notes")),
                facts: Text("\(apps.appName) folder"), onOpen: { apps.openNote(id) })
        case .noteEdited(let id, let title):
            ActionCard(
                title, glyph: apps.glyph(.notes),
                facts: Text("You’ve edited this note, so it was left as it is."),
                choices: {
                    Button("Open") { apps.openNote(id) }
                    Button("Save as New Note") { onAsk(String(localized: "Save “\(title)” as a new note")) }
                        .buttonStyle(.borderedProminent)
                })
        case .events(let start, let end, let events):
            ActionCard(
                CalendarCopy.span(from: start, to: end, calendar: calendar), glyph: apps.glyph(.calendar),
                facts: Text(CalendarCopy.count(events.count)), onOpen: { openDestination(.agenda(.calendar)) }
            ) {
                if !events.isEmpty { EventList(events: events, isOneDay: isOneDay(start, end)) }
            }
        case .accessOff(let app):
            ActionCard(
                String(localized: "\(apps.appName) can’t use \(app.name)"), glyph: apps.glyph(app),
                facts: Text("Nothing was read or changed. Allow it in System Settings."),
                choices: {
                    Button("Try Again") { onAsk(String(localized: "Try again")) }
                    Button("Open System Settings") { apps.openSettings(app) }.buttonStyle(.borderedProminent)
                })
        }
    }

    private func isOneDay(_ start: Date, _ end: Date) -> Bool {
        calendar.isDate(start, inSameDayAs: end.addingTimeInterval(-1))
    }
}

/// The events found, a line each in its calendar's colour, with the day when they span more than one.
private struct EventList: View {
    let events: [CalendarEvent]
    let isOneDay: Bool
    @Environment(\.calendar) private var calendar

    var body: some View {
        CappedScroll(maxHeight: Layout.toolOutputMaxHeight) {
            Grid(alignment: .leading, horizontalSpacing: Spacing.medium, verticalSpacing: Spacing.small) {
                ForEach(Array(events.enumerated()), id: \.offset) { _, event in
                    GridRow {
                        Text("\(Image(systemName: "circle.fill"))")
                            .font(Typography.caption)
                            .foregroundStyle(Palette.calendar(event.calendarColor))
                            .accessibilityHidden(true)
                        Text(
                            isOneDay
                                ? CalendarCopy.time(event, calendar: calendar)
                                : CalendarCopy.when(event, calendar: calendar)
                        )
                        .monospacedDigit()
                        .foregroundStyle(Palette.secondaryText)
                        Text(event.title).frame(maxWidth: .infinity, alignment: .leading)
                        Text(event.calendarName).foregroundStyle(Palette.secondaryText)
                    }
                    .lineLimit(1)
                }
            }
            .font(Typography.callout)
        }
    }
}

#Preview("Apple cards", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewWindowHeight)) {
    let day = Date(timeIntervalSince1970: 1_797_445_800)
    let events = [("Weekly stand-up", 10.0, 0.5, "#3987E5", "Work"), ("Dinner with Ana", 19.5, 1.5, "#199E70", "Home")]
        .map { title, hour, length, color, name in
            CalendarEvent(
                eventId: title, title: title, startDate: "", endDate: "",
                startMs: (day.timeIntervalSince1970 + hour * 3600) * 1000,
                endMs: (day.timeIntervalSince1970 + (hour + length) * 3600) * 1000, attendees: [], calendarName: name,
                calendarColor: color, isAllDay: false, isCancelled: false, isFree: false)
        }
    VStack(spacing: Spacing.medium) {
        AppleResultCard(result: .noteSaved(id: "n1", title: "Pricing options for Q1")) { _ in }
        AppleResultCard(result: .noteEdited(id: "n1", title: "Pricing options for Q1")) { _ in }
        AppleResultCard(result: .events(start: day, end: day.addingTimeInterval(86_400), events)) { _ in }
        AppleResultCard(result: .accessOff(.notes)) { _ in }
    }
    .environment(\.appleApps, AppleApps(appName: "Roci"))
    .padding(Spacing.large)
    .background(Palette.page)
}
