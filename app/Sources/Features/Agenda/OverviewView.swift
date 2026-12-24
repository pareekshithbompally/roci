import Client
import SwiftUI
import UI

/// Agenda › Overview: what needs you, today and new results; beside them, who owes, the week and what was discussed.
struct OverviewView: View {
    @Bindable var model: OverviewViewModel
    /// Records an occurrence (opening its call link first when `join`): the shell's one way to record an event.
    let record: (CalendarEvent, _ join: Bool) -> Void
    @Environment(\.openDestination) private var openDestination
    @Environment(\.calendar) private var calendar

    var body: some View {
        content.modifier(TodoDeleteConfirmation(model: model.todos))
    }

    /// The tab's chrome: the day and what needs you.
    var surface: PageSurface { PageSurface(subtitle: AgendaCopy.subtitle(Date(), needsYou: model.needsYou)) }

    @ViewBuilder private var content: some View {
        if model.isClear {
            EmptyState(AgendaCopy.clearTitle, systemImage: AgendaCopy.symbol, message: AgendaCopy.clearMessage)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            DestinationPage(
                width: .wide, failure: model.failure ?? model.todos.failure, isLoading: model.isOpening
            ) {
                SelfQuestionNotice()
                if let overview = model.overview {
                    SplitColumns {
                        lead(overview)
                    } aside: {
                        aside(overview)
                    }
                }
            }
            .measuresWidthClass()
        }
    }

    /// What needs the user now.
    @ViewBuilder private func lead(_ overview: Overview) -> some View {
        section(
            AgendaCopy.needsYou, count: overview.needsYou, more: overflow(overview.late.count, to: .agenda(.todos))
        ) {
            ForEach(overview.toApprove) { RunRow(run: $0, namesRoutine: true) }
            todoRows(overview.late)
            ForEach(overview.failed) { failed($0) }
        }
        today(overview)
        section(AgendaCopy.newResults, count: overview.newResults.count) {
            ForEach(overview.newResults) { RunRow(run: $0, namesRoutine: true) }
        }
    }

    /// What can wait.
    @ViewBuilder private func aside(_ overview: Overview) -> some View {
        section(AgendaCopy.waitingOn, count: overview.waiting.count) {
            ForEach(overview.waiting) { waiting($0) }
        }
        section(AgendaCopy.thisWeek, count: overview.thisWeek.count) {
            ForEach(overview.thisWeek) { event($0, day: CalendarCopy.day($0.event.start)) }
        }
        section(AgendaCopy.discussed, count: overview.discussed.count) {
            EntityChips(entities: overview.discussed)
        }
    }

    /// The next meeting's card, or why the calendar isn't here, then the rest of the day; a next meeting on a later day
    /// comes after, under that day.
    @ViewBuilder private func today(_ overview: Overview) -> some View {
        let next = overview.next.flatMap { $0.isToday ? $0 : nil }
        let rows = [next == nil ? 0 : 1, overview.laterToday.count, overview.dueToday.count].reduce(0, +)
        if let note = model.calendarNote {
            DestinationLink(note, systemImage: "calendar", to: .agenda(.calendar))
        }
        section(SharedCopy.today, count: rows, more: overflow(overview.dueToday.count, to: .agenda(.todos))) {
            if let next { card(next) }
            ForEach(overview.laterToday) { event($0) }
            todoRows(overview.dueToday)
        }
        if let next = overview.next, !next.isToday {
            PageSection(CalendarCopy.day(next.meeting.event.start)) { card(next) }
        }
    }

    /// The next meeting on the one card: when, what it offers now, and who it is with as Roci knows them.
    private func card(_ next: NextUp) -> some View {
        let meeting = next.meeting
        return ContentCard {
            Row(
                meeting.event.title,
                detail: HighlightedText(text: CalendarCopy.when(meeting.event, calendar: calendar)),
                systemImage: "calendar", hovers: false
            ) { EmptyView() }
            EventAction(
                upcoming: meeting, onRecord: { record(meeting.event, $0) },
                onOpenMeeting: { openDestination(.meeting(id: $0)) }
            )
            .padding(.leading, Spacing.snug)
            ForEach(next.briefs) { brief in
                PersonBriefView(brief: brief) { openDestination(.entity(id: $0)) }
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
        _ title: String, count: Int, more: Overflow? = nil, @ViewBuilder rows: () -> some View
    ) -> some View {
        if count > 0 {
            PageSection(title, count: count, rows: rows) {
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
            TodoItemRow(item: todo, model: model.todos)
        }
    }

    /// A meeting that stopped at a step: its phase says which; it opens on its notice.
    private func failed(_ meeting: Meeting) -> some View {
        DestinationLink(
            meeting.title, context: meeting.phase.label, systemImage: meeting.phase.systemImage,
            tint: meeting.phase.tint, when: SharedCopy.day(meeting.createdAt), to: .meeting(id: meeting.id))
    }

    /// A meeting on the calendar, with who is invited, and its `day` where a section holds several; opens the Calendar.
    private func event(_ upcoming: UpcomingEvent, day: String? = nil) -> some View {
        DestinationLink(
            upcoming.event.title, context: upcoming.invitees.isEmpty ? nil : CalendarCopy.invitees(upcoming),
            systemImage: "calendar", fact: day.map { .text($0) },
            when: CalendarCopy.time(upcoming.event, calendar: calendar), to: .agenda(.calendar))
    }

    /// Someone's open to-dos: the first and how many more; it opens their page, or To-dos when Roci doesn't know them.
    private func waiting(_ waiting: WaitingOn) -> some View {
        DestinationLink(
            waiting.owner, context: AgendaCopy.owed(waiting), systemImage: "person",
            when: waiting.todos.first.map(TodosCopy.due), isLate: waiting.todos.first?.section == .overdue,
            to: waiting.entityId.map { Destination.entity(id: $0) } ?? .agenda(.todos))
    }
}

#Preview("Overview", traits: .fixedLayout(width: Layout.previewWindowWidth, height: Layout.previewPaneHeight)) {
    let model = OverviewViewModel(client: MockClient.demo())
    Page(title: AgendaCopy.title) {
        OverviewView(model: model, record: { _, _ in }).task { await model.follow() }
    }
}
