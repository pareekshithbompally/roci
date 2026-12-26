import Bindings
import Client
import Foundation

extension UpcomingWeek {
    init(_ value: Bindings.UpcomingWeek) {
        self.init(
            enabled: value.enabled, events: value.events.map(UpcomingEvent.init),
            nextChangeAt: value.nextChangeAt.map(Date.init(unixMs:)))
    }
}

extension UpcomingEvent {
    init(_ value: Bindings.UpcomingEvent) {
        self.init(
            event: CalendarEvent(value.event), occurrenceKey: value.occurrenceKey, meetingId: value.meetingId,
            invitees: value.invitees, moreInvitees: Int(value.moreInvitees), notes: value.notes,
            action: value.action.map { $0 == .joinAndRecord ? .joinAndRecord : .record })
    }
}
