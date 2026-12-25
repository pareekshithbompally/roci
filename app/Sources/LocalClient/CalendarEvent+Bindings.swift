import Bindings
import Client
import Foundation

extension CalendarEvent {
    init(_ value: Bindings.CalendarEvent) {
        self.init(
            eventId: value.eventId,
            title: value.title,
            startDate: value.startDate,
            endDate: value.endDate,
            startMs: value.startMs,
            endMs: value.endMs,
            organizerName: value.organizerName,
            organizerEmail: value.organizerEmail,
            attendees: value.attendees.map(Attendee.init),
            location: value.location,
            notes: value.notes,
            url: value.url,
            calendarName: value.calendarName,
            calendarColor: value.calendarColor,
            isAllDay: value.isAllDay,
            isCancelled: value.isCancelled,
            isFree: value.isFree,
            meetingUrl: value.meetingUrl,
            meetingProvider: value.meetingProvider
        )
    }

    var bindings: Bindings.CalendarEvent {
        Bindings.CalendarEvent(
            eventId: eventId,
            title: title,
            startDate: startDate,
            endDate: endDate,
            startMs: startMs,
            endMs: endMs,
            organizerName: organizerName,
            organizerEmail: organizerEmail,
            attendees: attendees.map(\.bindings),
            location: location,
            notes: notes,
            url: url,
            calendarName: calendarName,
            calendarColor: calendarColor,
            isAllDay: isAllDay,
            isCancelled: isCancelled,
            isFree: isFree,
            meetingUrl: meetingUrl,
            meetingProvider: meetingProvider
        )
    }
}
