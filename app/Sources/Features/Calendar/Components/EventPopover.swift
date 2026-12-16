import Client
import SwiftUI
import UI

/// One occurrence's details (the kit's details popover): when and where, its call, Rust's offer, invitees, calendar.
struct EventPopover: View {
    let upcoming: UpcomingEvent
    let onJoin: () -> Void
    let onRecord: (_ join: Bool) -> Void
    let onOpenMeeting: (String) -> Void
    @Environment(\.calendar) private var calendar

    private var event: CalendarEvent { upcoming.event }

    var body: some View {
        DetailsPopover(
            title: event.title, text: upcoming.notes, facts: CalendarCopy.facts(upcoming, calendar: calendar)
        ) {
            Row(event.meetingProvider ?? CalendarCopy.noCallLink, systemImage: "video", hovers: false) {
                if event.meetingUrl != nil { Button(CalendarCopy.join, action: onJoin).controlSize(.small) }
            }
        } actions: {
            if let action = upcoming.action {
                Button(action == .joinAndRecord ? CalendarCopy.joinAndRecord : CalendarCopy.record) {
                    onRecord(action == .joinAndRecord)
                }
                .buttonStyle(.borderedProminent)
            } else if let meetingId = upcoming.meetingId {
                ItemAction(SharedCopy.openMeeting, systemImage: "arrow.up.forward") { onOpenMeeting(meetingId) }
            }
        }
    }
}
