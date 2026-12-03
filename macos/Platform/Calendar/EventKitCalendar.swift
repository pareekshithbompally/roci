import Client
import EventKit
import Foundation

/// The user's calendars through EventKit, for reminders, call detection and the Upcoming screen.
final class EventKitCalendar: CalendarStore {
    private let eventKit: EventKitStore

    init(eventKit: EventKitStore) {
        self.eventKit = eventKit
    }

    func events(start: Date, end: Date) throws -> [Client.CalendarEvent] {
        guard eventKit.access(to: .event) == .authorized else {
            throw PlatformFailure.unavailable("calendar access is off")
        }
        return eventKit.sync { store in
            // `calendars: nil` reads every event calendar.
            let predicate = store.predicateForEvents(withStart: start, end: end, calendars: nil)
            return store.events(matching: predicate).map(Self.event)
        }
    }

    private static func event(_ event: EKEvent) -> Client.CalendarEvent {
        let organizer = event.organizer
        return Client.CalendarEvent(
            // Stable across reads (a meeting recorded from it links back): never a random stand-in.
            eventId: event.eventIdentifier ?? event.calendarItemIdentifier,
            title: event.title ?? "Untitled",
            startDate: event.startDate.formatted(.iso8601),
            endDate: event.endDate.formatted(.iso8601),
            startMs: event.startDate.timeIntervalSince1970 * 1000,
            endMs: event.endDate.timeIntervalSince1970 * 1000,
            organizerName: organizer?.name,
            organizerEmail: organizer.flatMap(email),
            attendees: (event.attendees ?? []).compactMap { attendee($0, organizer: organizer) },
            location: event.location.flatMap { $0.isEmpty ? nil : $0 },
            notes: event.notes.flatMap { $0.isEmpty ? nil : $0 },
            url: event.url?.absoluteString,
            calendarName: event.calendar?.title ?? "Unknown",
            calendarColor: event.calendar.flatMap { hexColor($0.cgColor) },
            isAllDay: event.isAllDay,
            isCancelled: event.status == .canceled,
            isFree: event.availability == .free)
    }

    /// People only: resource rooms and unknown participants are skipped.
    private static func attendee(_ participant: EKParticipant, organizer: EKParticipant?) -> Attendee? {
        guard participant.participantType == .person else { return nil }
        let status =
            switch participant.participantStatus {
            case .accepted: "accepted"
            case .declined: "declined"
            case .tentative: "tentative"
            default: "pending"
            }
        return Attendee(
            name: participant.name, email: email(participant), status: status,
            isOrganizer: participant.isCurrentUser && organizer?.isCurrentUser == true,
            isCurrentUser: participant.isCurrentUser)
    }

    /// The participant's address, when EventKit has one (it isn't public API on every participant).
    private static func email(_ participant: EKParticipant) -> String? {
        guard participant.responds(to: NSSelectorFromString("emailAddress")) else { return nil }
        return participant.value(forKey: "emailAddress") as? String
    }

    /// `#rrggbb` from a calendar's colour (sRGB).
    private static func hexColor(_ color: CGColor?) -> String? {
        guard let color, let srgb = CGColorSpace(name: CGColorSpace.sRGB),
            let rgb = color.converted(to: srgb, intent: .defaultIntent, options: nil),
            let components = rgb.components, components.count >= 3
        else { return nil }
        let byte = { (value: CGFloat) in Int((min(max(value, 0), 1) * 255).rounded()) }
        return String(format: "#%02x%02x%02x", byte(components[0]), byte(components[1]), byte(components[2]))
    }
}
