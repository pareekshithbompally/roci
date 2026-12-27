import Client
import Foundation
import UI

/// What each suggestion on the new chat page says.
enum StartCopy {
    /// A meeting this near says how many minutes are left.
    private static let soonMinutes = 60

    static func offer(_ card: StartCard, now: Date) -> Offer {
        switch card {
        case .meeting(let upcoming): meeting(upcoming, now: now)
        case .approval(let run):
            Offer(
                art: .approval, title: RoutinesCopy.toApprove(run.waiting), action: String(localized: "Review"),
                fact: run.routineName)
        case .result(let run):
            Offer(
                art: .routine, title: RoutinesCopy.headline(run), action: String(localized: "Read"),
                fact: run.routineName)
        case .todo(let todo):
            Offer(art: .todo, title: todo.text, action: TodosCopy.markDone, fact: String(localized: "Due today"))
        case .firstRecording:
            Offer(
                art: .recording, title: String(localized: "Record your first meeting"), action: CalendarCopy.record,
                fact: String(localized: "Notes and to-dos after"))
        case .connectCalendar:
            Offer(
                art: .meeting(day: day(of: now)), title: String(localized: "See your next meeting"),
                action: String(localized: "Connect"), fact: CalendarCopy.title)
        case .morningPlan:
            Offer(
                art: .routine, title: String(localized: "Plan every morning"), action: String(localized: "Set Up"),
                fact: String(localized: "You pick the time"))
        }
    }

    /// The question Brief Me puts in the composer.
    static func briefQuestion(_ title: String) -> String { String(localized: "Brief me for “\(title)”") }

    private static func meeting(_ upcoming: UpcomingEvent, now: Date) -> Offer {
        let start = upcoming.event.start
        let minutes = Int((start.timeIntervalSince(now) / 60).rounded(.up))
        return Offer(
            art: .meeting(day: day(of: start)), title: upcoming.event.title, action: action(upcoming.startOffer),
            fact: minutes <= soonMinutes ? left(minutes) : SharedCopy.namedDayAndTime(start))
    }

    /// "In 12 min", or "Now" once it has begun.
    private static func left(_ minutes: Int) -> String {
        minutes > 0 ? String(localized: "In \(minutes) min") : String(localized: "Now")
    }

    private static func action(_ offer: StartOffer) -> String {
        switch offer {
        case .record(let join): join ? CalendarCopy.joinAndRecord : CalendarCopy.record
        case .open: SharedCopy.open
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
