import Client
import SwiftUI
import UI

/// One occurrence's popover: when and where, its call, Rust's offer (Record, Open Meeting), invitees, calendar, notes.
struct EventPopover: View {
    let upcoming: UpcomingEvent
    let onJoin: () -> Void
    let onRecord: (_ join: Bool) -> Void
    let onOpenMeeting: (String) -> Void
    @Environment(\.calendar) private var calendar

    private var event: CalendarEvent { upcoming.event }

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            VStack(alignment: .leading, spacing: Spacing.xSmall) {
                Text(event.title).font(Typography.heading).foregroundStyle(Palette.primaryText)
                Text(CalendarCopy.when(event, calendar: calendar)).foregroundStyle(Palette.secondaryText)
                if let location = event.location { Text(location).foregroundStyle(Palette.tertiaryText) }
            }
            Row(event.meetingProvider ?? CalendarCopy.noCallLink, systemImage: "video", hovers: false) {
                if event.meetingUrl != nil { Button(CalendarCopy.join, action: onJoin).controlSize(.small) }
            }
            actions
            if !upcoming.invitees.isEmpty {
                Row(CalendarCopy.invitees(upcoming), systemImage: "person.2", hovers: false) { EmptyView() }
                    .help(CalendarCopy.invitees)
            }
            Row(
                event.calendarName, systemImage: "circle.fill", tint: Palette.calendar(event.calendarColor),
                hovers: false
            ) {
                EmptyView()
            }
            .help(CalendarCopy.calendar)
            if let notes = upcoming.notes {
                Divider()
                Text(notes)
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    .textSelection(.enabled)
            }
        }
        .font(Typography.body)
        .padding(Spacing.large)
        .frame(width: Layout.eventPopoverWidth, alignment: .leading)
    }

    /// Rust's offer for now: Record or Join & Record, else Open Meeting once it was recorded.
    @ViewBuilder private var actions: some View {
        if let action = upcoming.action {
            Button {
                onRecord(action == .joinAndRecord)
            } label: {
                Text(action == .joinAndRecord ? CalendarCopy.joinAndRecord : CalendarCopy.record)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
        } else if let meetingId = upcoming.meetingId {
            Button {
                onOpenMeeting(meetingId)
            } label: {
                Label(CalendarCopy.openMeeting, systemImage: "arrow.up.forward").frame(maxWidth: .infinity)
            }
            .controlSize(.large)
        }
    }
}
