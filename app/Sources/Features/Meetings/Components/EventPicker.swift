import Client
import SwiftUI
import UI

/// A sheet that picks which of a day's calendar events a meeting was.
struct EventPicker: View {
    let day: Date
    let client: any BackendClient
    /// The one chosen; nil when cancelled.
    let done: (CalendarEvent?) -> Void
    @Environment(\.calendar) private var calendar
    @State private var query = ""
    @State private var events: [UpcomingEvent]?
    @State private var failure: String?
    @State private var picked: String?

    var body: some View {
        FormSheet(
            MeetingCopy.linkEventTitle(day), action: MeetingCopy.linkEvent, canSubmit: chosen != nil,
            failure: failure, onCancel: { done(nil) }, onSubmit: { done(chosen) }
        ) {
            SearchList(
                MeetingCopy.searchEvents, query: $query, items: shown, empty: MeetingCopy.noEvents,
                loading: MeetingCopy.loadingEvents
            ) { upcoming in
                Button {
                    picked = upcoming.id
                } label: {
                    Row(upcoming.event.title, systemImage: "calendar", isSelected: picked == upcoming.id) {
                        Text(CalendarCopy.time(upcoming.event, calendar: calendar))
                            .font(Typography.figure)
                            .foregroundStyle(Palette.secondaryText)
                    }
                }
                .buttonStyle(.plain)
            }
        }
        .task { await read() }
    }

    /// The day's events whose titles hold what is typed; nil until read.
    private var shown: [UpcomingEvent]? {
        let typed = query.trimmingCharacters(in: .whitespaces)
        return events?.filter { typed.isEmpty || $0.event.title.localizedCaseInsensitiveContains(typed) }
    }

    private var chosen: CalendarEvent? { shown?.first { $0.id == picked }?.event }

    private func read() async {
        guard let span = calendar.dateInterval(of: .day, for: day) else { return }
        do {
            events = try await client.listUpcoming(start: span.start, end: span.end).events
        } catch {
            (events, failure) = ([], CalendarCopy.failedTitle)
        }
    }
}

#Preview("Event picker", traits: .sizeThatFitsLayout) {
    EventPicker(day: .now, client: MockClient.demo()) { _ in }
}
