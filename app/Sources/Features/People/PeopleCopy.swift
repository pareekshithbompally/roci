import Client
import Foundation
import UI

/// Every word People & Projects shows, and what other screens say about a person, organization or project.
enum PeopleCopy {
    static let title = String(localized: "People & Projects")
    static let symbol = "person.2"
    static let empty = String(localized: "The people, organizations and projects in your meetings appear here.")
    static let noMatch = String(localized: "Nothing matches.")
    static let search = String(localized: "Search People & Projects")
    static let loadFailed = String(localized: "Couldn’t load people and projects.")
    static let loading = String(localized: "Loading…")
    static let actionFailed = String(localized: "Couldn’t do that. Try again.")
    static let gone = String(localized: "Your meetings and memories don’t mention this any more.")

    static let show = String(localized: "Show")
    static func show(_ show: PeopleShow) -> String {
        switch show {
        case .all: String(localized: "All")
        case .person: String(localized: "People")
        case .organization: String(localized: "Organizations")
        case .project: String(localized: "Projects")
        }
    }

    static func tab(_ tab: PeopleViewModel.Tab) -> String {
        switch tab {
        case .list: String(localized: "List")
        case .graph: String(localized: "Graph")
        }
    }

    /// The list's groups and columns.
    static let main = String(localized: "Main")
    static let others = String(localized: "Others")
    static let nameColumn = String(localized: "Name")
    static let kindColumn = String(localized: "Kind")
    static let meetingsColumn = String(localized: "Meetings")
    static func count(main: Int, all: Int) -> String { String(localized: "\(main) main · \(all) in all") }

    static func mostDiscussed(_ limit: Int) -> String { String(localized: "The \(limit) most discussed") }

    /// Back from the graph around one person to everyone's.
    static let showEveryone = String(localized: "Show Everyone")
    /// What the graph's other points are.
    static let meetings = String(localized: "Meetings")
    static let memories = String(localized: "Memories")
    static let open = String(localized: "Open")

    static func kind(_ kind: String) -> String {
        switch kind {
        case "person": String(localized: "Person")
        case "organization": String(localized: "Organization")
        case "project": String(localized: "Project")
        case "meeting": String(localized: "Meeting")
        case "fact": String(localized: "Memory")
        default: kind
        }
    }

    static func meetingCount(_ count: Int) -> String {
        String(AttributedString(localized: "^[\(count) meeting](inflect: true)").characters)
    }

    /// A reply's sources: "3 people and projects".
    static func sourceCount(_ count: Int) -> String {
        count == 1 ? String(localized: "1 person or project") : String(localized: "\(count) people and projects")
    }

    /// "Person · 6 meetings".
    static func facts(_ entity: Entity) -> String {
        kind(entity.entityType) + MenuOption.factSeparator + meetingCount(entity.meetings)
    }

    /// "Person · 6 meetings · also “priya”".
    static func subtitle(_ detail: EntityDetail) -> String {
        let names = detail.otherNames.map { String(localized: "“\($0)”") }
        guard !names.isEmpty else { return facts(detail.entity) }
        return facts(detail.entity) + MenuOption.factSeparator
            + String(localized: "also \(names.formatted(.list(type: .and, width: .narrow)))")
    }

    /// A page's ⋯ menu.
    static let more = String(localized: "More")
    static let thisIsMe = String(localized: "This Is Me")
    static func ask(_ entity: Entity) -> String { String(localized: "Ask About \(entity.name)") }
    static func question(_ entity: Entity) -> String { String(localized: "What should I know about \(entity.name)?") }
    static let showInGraph = String(localized: "Show in Graph")
    static func openEntity(_ entity: Entity) -> String { String(localized: "Open \(entity.name)") }

    /// A page's sections.
    static let openTodos = String(localized: "Open To-dos")
    static let remembered = String(localized: "Remembered")
    static let connections = String(localized: "Connections")
    static let showAll = String(localized: "Show All")
    static func newest(_ count: Int) -> String { String(localized: "The newest \(count) are shown.") }

    /// A connection as a sentence: "Leads Q3 Launch", or from its other end "Dana Ortiz works with Priya Raman".
    static func connection(_ relation: EntityRelation, of entity: Entity) -> String {
        guard relation.outgoing else { return "\(relation.other) \(relation.relation) \(entity.name)" }
        return relation.relation.prefix(1).localizedUppercase + relation.relation.dropFirst() + " " + relation.other
    }

    static func day(_ date: Date) -> String { date.formatted(.dateTime.day().month(.abbreviated)) }

    /// Same Person As…
    static func same(_ entity: Entity) -> String {
        switch entity.entityType {
        case "organization": String(localized: "Same Organization As…")
        case "project": String(localized: "Same Project As…")
        default: String(localized: "Same Person As…")
        }
    }
    static let choose = String(localized: "Choose")
    static let chooseEllipsis = String(localized: "Choose…")
    static let combine = String(localized: "Combine")
    static func combineQuestion(_ other: Entity, into kept: Entity) -> String {
        String(localized: "Is \(other.name) the same as \(kept.name)?")
    }
    static func combineMessage(_ other: Entity, into kept: Entity) -> String {
        String(
            localized:
                "Everything about \(other.name) moves to \(kept.name), and that name will always mean \(kept.name). This can’t be undone."
        )
    }

    /// Before a meeting.
    static func lastMet(_ date: Date) -> String { String(localized: "Last met \(day(date))") }
    /// A to-do of the user's own: "You · Yesterday".
    static func yours(_ due: String) -> String {
        let you = String(localized: "You")
        return due.isEmpty ? you : you + MenuOption.factSeparator + due
    }

    /// A meeting's Related section.
    static let related = String(localized: "Related")
    static let similar = String(localized: "Similar subject")

    /// Settings › Personalization › Prompts.
    static let youInMeetings = String(localized: "You in Meetings")
    static let youInMeetingsDetail = String(localized: "Who you are when a meeting mentions you.")
    static let notChosen = String(localized: "Not chosen")
}
