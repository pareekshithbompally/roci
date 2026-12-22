import Client
import Foundation
import UI

/// Every word the Agenda shows: its sidebar row, its tabs and the Overview.
enum AgendaCopy {
    static let title = String(localized: "Agenda")
    static let symbol = "calendar.badge.checkmark"

    /// A tab's name, one word each.
    static func tab(_ tab: AgendaTab) -> String {
        switch tab {
        case .overview: String(localized: "Overview")
        case .todos: TodosCopy.title
        case .calendar: CalendarCopy.title
        case .people: String(localized: "People")
        }
    }

    /// A tab's symbol, where ⌘K lists it.
    static func symbol(_ tab: AgendaTab) -> String {
        switch tab {
        case .overview: symbol
        case .todos: "checklist"
        case .calendar: "calendar"
        case .people: PeopleCopy.symbol
        }
    }

    // MARK: The Overview

    static let loadFailed = String(localized: "Couldn’t load the overview")
    static let clearTitle = String(localized: "Nothing Needs You")
    static let clearMessage = String(
        localized: "Routine results, late to-dos, your next meeting and what others owe you appear here.")
    static let newResults = String(localized: "New Results")
    static let needsYou = String(localized: "Needs You")
    static let nextUp = String(localized: "Next Up")
    static let laterToday = String(localized: "Later Today")
    static let waitingOn = String(localized: "Waiting On")
    static let thisWeek = String(localized: "This Week")
    static let discussed = String(localized: "Most Discussed")
    static let calendarUnread = String(localized: "Your meetings can’t be shown")

    /// The link to the tab holding all of a section's `count`.
    static func all(_ count: Int) -> String { String(localized: "All \(count)") }

    /// "3 need you", the sidebar's count read out.
    static func needCount(_ count: Int) -> String {
        count == 1 ? String(localized: "1 needs you") : String(localized: "\(count) need you")
    }

    /// "Mon 21 Dec · 3 need you".
    static func subtitle(_ day: Date, needsYou: Int) -> String {
        let date = day.formatted(.dateTime.weekday(.abbreviated).day().month())
        return needsYou > 0 ? date + MenuOption.factSeparator + needCount(needsYou) : date
    }

    /// What someone owes: "Sign off the launch date, and 2 more".
    static func owed(_ waiting: WaitingOn) -> String {
        guard let first = waiting.todos.first?.text else { return "" }
        let more = waiting.todos.count - 1
        return more > 0 ? String(localized: "\(first), and \(more) more") : first
    }
}
