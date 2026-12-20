import Client
import SwiftUI
import UI

/// What an occurrence offers now, as Rust decided: Record or Join & Record, else Open Meeting once it was recorded.
struct EventAction: View {
    let upcoming: UpcomingEvent
    let onRecord: (_ join: Bool) -> Void
    let onOpenMeeting: (String) -> Void

    var body: some View {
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
