import Client
import SwiftUI
import UI

/// Agenda › Calendar: the week as Calendar.app draws it, an event's popover to record it. Its chrome joins Agenda's tabs.
public struct CalendarView: View {
    @Bindable var model: CalendarViewModel
    /// Records an occurrence (opening its call link first when `join`): the shell's one way to record an event.
    let record: (CalendarEvent, _ join: Bool) -> Void
    let openSettings: () -> Void
    @Environment(\.openDestination) private var openDestination
    @State private var widthClass = WidthClass.regular

    public init(
        model: CalendarViewModel, record: @escaping (CalendarEvent, _ join: Bool) -> Void,
        openSettings: @escaping () -> Void
    ) {
        self.model = model
        self.record = record
        self.openSettings = openSettings
    }

    public var body: some View {
        content
            .measuresWidthClass($widthClass)
            .onChange(of: widthClass, initial: true) { model.isCompact = widthClass == .compact }
    }

    @ViewBuilder private var content: some View {
        switch model.blocked {
        case .integrationOff:
            EmptyState(
                CalendarCopy.offTitle, systemImage: "calendar", message: CalendarCopy.offMessage,
                action: PageAction(CalendarCopy.openSettings, systemImage: "gearshape", action: openSettings))
        case .needsAccess:
            EmptyState(
                CalendarCopy.needsAccessTitle, systemImage: "calendar", message: CalendarCopy.needsAccessMessage,
                action: PageAction(CalendarCopy.allow, systemImage: "checkmark") { Task { await model.allowAccess() } })
        case .accessDenied:
            EmptyState(
                CalendarCopy.deniedTitle, systemImage: "calendar.badge.exclamationmark",
                message: CalendarCopy.deniedMessage,
                action: PageAction(CalendarCopy.openSystemSettings, systemImage: "gearshape") {
                    model.openSystemSettings()
                })
        case .readFailed:
            EmptyState(
                CalendarCopy.failedTitle, systemImage: "exclamationmark.triangle",
                action: PageAction(SharedCopy.tryAgain, systemImage: "arrow.clockwise") {
                    Task { await model.reload() }
                })
        case nil:
            WeekGrid(days: model.days, items: items, selection: $model.selection) { item in
                if let upcoming = model.upcoming(item.id) { popover(upcoming) }
            }
        }
    }

    /// The events as the grid draws them: in their calendar's colour, marked when recorded.
    private var items: [WeekGridItem] {
        model.shown.map { upcoming in
            let event = upcoming.event
            return WeekGridItem(
                id: upcoming.id, title: event.title, start: Date(timeIntervalSince1970: event.startMs / 1000),
                end: Date(timeIntervalSince1970: event.endMs / 1000), isAllDay: event.isAllDay,
                tint: Palette.calendar(event.calendarColor), isMarked: upcoming.meetingId != nil)
        }
    }

    private func popover(_ upcoming: UpcomingEvent) -> some View {
        EventPopover(
            upcoming: upcoming, briefs: model.briefs,
            onJoin: { model.join(upcoming.event) },
            onRecord: { join in
                model.selection = nil
                record(upcoming.event, join)
            },
            onOpenMeeting: { id in
                model.selection = nil
                openDestination(.meeting(id: id))
            },
            onOpenEntity: { id in
                model.selection = nil
                openDestination(.entity(id: id))
            })
    }

    /// The tab's chrome: the span shown; its controls are `CalendarNavigation`.
    var surface: PageSurface { PageSurface(subtitle: CalendarCopy.span(model.days)) }
}

/// Calendars (the tab's filter, so first), ‹ Today › and Go to Date: toolbar controls data can't describe.
struct CalendarNavigation: View {
    let model: CalendarViewModel

    var body: some View {
        Menu {
            ForEach(model.calendars, id: \.name) { calendar in
                Toggle(
                    calendar.name,
                    isOn: Binding(
                        get: { !model.hiddenCalendars.contains(calendar.name) },
                        set: { model.setCalendar(calendar.name, shown: $0) }))
            }
        } label: {
            Label(CalendarCopy.calendars, systemImage: "line.3.horizontal.decrease")
        }
        .help(CalendarCopy.calendars)
        .disabled(model.calendars.isEmpty)
        // ‹ Today ›, as Calendar.app: Today stays in place, greyed while today is on screen.
        ControlGroup {
            Button(CalendarCopy.previous, systemImage: "chevron.left") { model.move(-1) }
            Button(CalendarCopy.today) { model.goToToday() }.disabled(!model.showsToday)
            Button(CalendarCopy.next, systemImage: "chevron.right") { model.move(1) }
        }
        // A month to pick a day from; picking one shows that day's span.
        DatePickerButton(
            CalendarCopy.goToDate, date: Binding(get: { model.anchor }, set: { model.go(to: $0) }))
    }
}

#Preview("Calendar", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    Page(title: "Agenda") {
        CalendarView(
            model: CalendarViewModel(client: MockClient.demo(), system: PreviewSystemServices()), record: { _, _ in },
            openSettings: {})
    }
}
