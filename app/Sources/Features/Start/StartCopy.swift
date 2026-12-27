import Client
import Foundation
import UI

/// What each suggestion on the new chat page says.
enum StartCopy {
    /// A meeting this near is pressing, and says how many minutes are left.
    private static let soonMinutes = 60

    static func offer(_ card: StartCard, now: Date) -> Offer {
        switch card {
        case .meeting(let upcoming): meeting(upcoming, now: now)
        case .approval(let run):
            Offer(
                art: .approval, lead: AgendaCopy.needsYou, isPressing: true, title: RoutinesCopy.toApprove(run.waiting),
                detail: run.routineName, action: String(localized: "Review"))
        case .result(let run):
            Offer(
                art: .routine, lead: run.routineName, title: RoutinesCopy.headline(run),
                detail: SharedCopy.namedDayAndTime(run.createdAt), mark: .news(String(localized: "New")),
                action: String(localized: "Read"))
        case .todo(let todo):
            Offer(
                art: .todo, lead: String(localized: "Due today"), isPressing: true, title: todo.text,
                detail: todo.meetingTitle, action: TodosCopy.done)
        case .firstRecording:
            Offer(
                art: .recording, lead: String(localized: "Meetings"),
                title: String(localized: "Record your first meeting"),
                detail: String(localized: "Notes and to-dos after"), action: CalendarCopy.record)
        case .connectCalendar:
            Offer(
                art: .meeting(day: day(of: now)), lead: CalendarCopy.title,
                title: String(localized: "See your next meeting here"),
                detail: String(localized: "Read on this Mac"), action: String(localized: "Connect"))
        case .morningPlan:
            Offer(
                art: .routine, lead: RoutinesCopy.title, title: String(localized: "Plan every morning"),
                detail: String(localized: "You pick the time"), action: String(localized: "Set Up"))
        }
    }

    /// The question Brief Me puts in the composer.
    static func briefQuestion(_ title: String) -> String { String(localized: "Brief me for “\(title)”") }

    private static func meeting(_ upcoming: UpcomingEvent, now: Date) -> Offer {
        let start = upcoming.event.start
        let minutes = Int((start.timeIntervalSince(now) / 60).rounded(.up))
        let isSoon = minutes <= soonMinutes
        let people = Offer.Mark.people(upcoming.invitees, more: upcoming.moreInvitees)
        return Offer(
            art: .meeting(day: day(of: start)), lead: isSoon ? left(minutes) : SharedCopy.namedDayAndTime(start),
            isPressing: isSoon, title: upcoming.event.title,
            detail: upcoming.invitees.isEmpty ? upcoming.event.location : CalendarCopy.invitees(upcoming),
            mark: upcoming.invitees.isEmpty ? nil : people, action: action(upcoming.startOffer))
    }

    /// "In 12 min", or "Now" once it has begun.
    private static func left(_ minutes: Int) -> String {
        minutes > 0 ? String(localized: "In \(minutes) min") : String(localized: "Now")
    }

    private static func action(_ offer: StartOffer) -> String {
        switch offer {
        case .record(let join): join ? CalendarCopy.joinAndRecord : CalendarCopy.record
        case .open: SharedCopy.openMeeting
        case .brief: String(localized: "Brief Me")
        }
    }

    private static func day(of date: Date) -> Int { Calendar.current.component(.day, from: date) }
}

/// What a suggested meeting's button does.
enum StartOffer: Equatable {
    /// Records it, opening its call first when `join`.
    case record(join: Bool)
    /// Opens the meeting already recorded from it.
    case open(meetingId: String)
    /// Asks for a brief: it is too early to record.
    case brief
}

extension UpcomingEvent {
    var startOffer: StartOffer {
        if let action { return .record(join: action == .joinAndRecord) }
        return meetingId.map(StartOffer.open) ?? .brief
    }
}
