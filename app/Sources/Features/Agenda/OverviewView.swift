import Client
import SwiftUI
import UI

/// Agenda › Overview: what needs you, the next meeting and who is in it, the rest of today and the week, who owes.
struct OverviewView: View {
    @Bindable var model: OverviewViewModel
    /// Records an occurrence (opening its call link first when `join`): the shell's one way to record an event.
    let record: (CalendarEvent, _ join: Bool) -> Void
    @Environment(\.openDestination) private var openDestination
    @Environment(\.calendar) private var calendar

    var body: some View {
        content
            .pageSurface(surface, perform: perform)
            .formPane(isOpen: Bindable(model.todos).isFormOpen)
            .modifier(TodoDeleteConfirmation(model: model.todos))
    }

    /// The page's chrome: the day and what needs you, ＋ in the dock, the to-do form in the pane.
    private var surface: PageSurface {
        PageSurface(
            subtitle: AgendaCopy.subtitle(Date(), needsYou: model.needsYou),
            dock: SurfaceDock(actions: [
                SurfaceAction(Action.newTodo.rawValue, title: TodosCopy.newTodo, systemImage: "plus")
            ]),
            pane: [.form])
    }

    /// The page's actions, by their ids in the surface.
    private enum Action: String {
        case newTodo
    }

    private func perform(_ event: SurfaceEvent) {
        if event == .action(Action.newTodo.rawValue) { model.todos.isFormOpen = true }
    }

    @ViewBuilder private var content: some View {
        if model.isClear {
            EmptyState(AgendaCopy.clearTitle, systemImage: AgendaCopy.symbol, message: AgendaCopy.clearMessage)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            DestinationPage(failure: model.failure ?? model.todos.failure, isLoading: model.isOpening) {
                if let overview = model.overview {
                    VStack(alignment: .leading, spacing: Layout.sectionGap) { sections(overview) }
                }
            }
        }
    }

    @ViewBuilder private func sections(_ overview: Overview) -> some View {
        section(
            AgendaCopy.needsYou, "exclamationmark.circle", count: model.needsYou,
            more: overflow(overview.late.count, to: .todos)
        ) {
            todoRows(overview.late)
            ForEach(overview.failed) { failed($0) }
        }
        nextUp(overview.next)
        section(
            AgendaCopy.laterToday, "calendar", count: overview.laterToday.count + overview.dueToday.count,
            more: overflow(overview.dueToday.count, to: .todos)
        ) {
            ForEach(overview.laterToday) { event($0) }
            todoRows(overview.dueToday)
        }
        section(
            AgendaCopy.waitingOn, "hourglass", count: overview.waiting.count,
            more: overflow(overview.waiting.count, to: .todos)
        ) {
            ForEach(overview.waiting.prefix(OverviewViewModel.preview)) { waiting($0) }
        }
        section(AgendaCopy.thisWeek, "calendar.badge.clock", count: overview.thisWeek.count) {
            ForEach(model.thisWeek) { day in
                PageSectionLabel(day.title).padding(.top, Spacing.small)
                ForEach(day.items) { event($0) }
            }
        }
        section(AgendaCopy.discussed, PeopleCopy.symbol, count: overview.discussed.count) {
            EntityChips(entities: overview.discussed)
        }
    }

    /// The next meeting on the one card: when, who it is with as Roci knows them, and what it offers now; else why the
    /// calendar isn't here.
    @ViewBuilder private func nextUp(_ next: NextUp?) -> some View {
        if let next {
            PageSection(AgendaCopy.nextUp, systemImage: "clock") {
                ContentCard {
                    let meeting = next.meeting
                    let when = CalendarCopy.when(meeting.event, calendar: calendar)
                    Row(
                        meeting.event.title, detail: HighlightedText(text: when), systemImage: "calendar", hovers: false
                    ) {
                        EventAction(
                            upcoming: meeting, onRecord: { record(meeting.event, $0) },
                            onOpenMeeting: { openDestination(.meeting(id: $0)) })
                    }
                    ForEach(next.briefs) { brief in
                        PersonBriefView(brief: brief) { openDestination(.entity(id: $0)) }
                    }
                }
            }
        } else if let note = model.calendarNote {
            PageSection(AgendaCopy.nextUp, systemImage: "clock") {
                DestinationLink(note, systemImage: "calendar", to: .calendar) { EmptyView() }
            }
        }
    }

    /// A section's link to the tab holding all `count`, when there are more than it shows.
    private struct Overflow {
        let count: Int
        let tab: Destination
    }

    private func overflow(_ count: Int, to tab: Destination) -> Overflow? {
        count > OverviewViewModel.preview ? Overflow(count: count, tab: tab) : nil
    }

    /// One section under its heading, ending in its tab's link when it holds more; nothing when it has none.
    @ViewBuilder private func section(
        _ title: String, _ systemImage: String, count: Int, more: Overflow? = nil, @ViewBuilder rows: () -> some View
    ) -> some View {
        if count > 0 {
            PageSection(title, systemImage: systemImage, count: count, rows: rows) {
                if let more {
                    Button(AgendaCopy.all(more.count)) { openDestination(more.tab) }
                        .buttonStyle(.link)
                        .frame(maxWidth: .infinity, alignment: .trailing)
                }
            }
        }
    }

    /// The first of `todos`, each with the To-dos tab's actions.
    private func todoRows(_ todos: [TodoItem]) -> some View {
        ForEach(todos.prefix(OverviewViewModel.preview)) { todo in
            TodoItemRow(item: todo, model: model.todos, columns: TodoList.sectionColumns)
        }
    }

    /// A meeting that stopped at a step: its phase says which; it opens on its notice.
    private func failed(_ meeting: Meeting) -> some View {
        DestinationLink(
            meeting.title, detail: meeting.phase.label, systemImage: meeting.phase.systemImage,
            tint: meeting.phase.tint, to: .meeting(id: meeting.id)
        ) {
            Text(PeopleCopy.day(meeting.createdAt))
        }
    }

    /// A meeting on the calendar, with who is invited; it opens the Calendar.
    private func event(_ upcoming: UpcomingEvent) -> some View {
        DestinationLink(
            upcoming.event.title, detail: upcoming.invitees.isEmpty ? nil : CalendarCopy.invitees(upcoming),
            systemImage: "calendar", to: .calendar
        ) {
            Text(CalendarCopy.time(upcoming.event, calendar: calendar))
        }
    }

    /// Someone's open to-dos: the first and how many more; it opens their page, or To-dos when Roci doesn't know them.
    private func waiting(_ waiting: WaitingOn) -> some View {
        DestinationLink(
            waiting.owner, detail: AgendaCopy.owed(waiting), systemImage: "person",
            to: waiting.entityId.map { Destination.entity(id: $0) } ?? .todos
        ) {
            Text(waiting.todos.first.map(TodosCopy.due) ?? "")
        }
    }
}

#Preview("Overview", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let model = OverviewViewModel(client: MockClient.demo())
    Page(title: AgendaCopy.title) {
        OverviewView(model: model, record: { _, _ in }).task { await model.follow() }
    }
}
