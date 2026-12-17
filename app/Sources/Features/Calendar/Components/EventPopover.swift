import Client
import SwiftUI
import UI

/// One occurrence's details (the kit's details popover): its call, who it is with, when and where, Rust's offer.
struct EventPopover: View {
    let upcoming: UpcomingEvent
    let briefs: [PersonBrief]
    let onJoin: () -> Void
    let onRecord: (_ join: Bool) -> Void
    let onOpenMeeting: (String) -> Void
    let onOpenEntity: (String) -> Void
    @Environment(\.calendar) private var calendar

    private var event: CalendarEvent { upcoming.event }

    var body: some View {
        DetailsPopover(
            title: event.title, text: upcoming.notes, facts: CalendarCopy.facts(upcoming, calendar: calendar)
        ) {
            Row(event.meetingProvider ?? CalendarCopy.noCallLink, systemImage: "video", hovers: false) {
                if event.meetingUrl != nil { Button(CalendarCopy.join, action: onJoin).controlSize(.small) }
            }
            if !briefs.isEmpty {
                Divider()
                CappedScroll(maxHeight: Layout.detailsTextMaxHeight) {
                    VStack(alignment: .leading, spacing: Spacing.medium) {
                        ForEach(briefs) { brief in PersonBriefView(brief: brief, onOpen: onOpenEntity) }
                    }
                }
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
