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

    static let display = String(localized: "View")
    static func display(_ display: PeopleViewModel.Display) -> String {
        switch display {
        case .list: String(localized: "List")
        case .graph: String(localized: "Graph")
        }
    }

    /// Under the main ones' cards.
    static let others = String(localized: "Others")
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

    /// "Person · 6 meetings".
    static func facts(_ entity: Entity) -> String {
        kind(entity.entityType) + MenuOption.factSeparator + meetingCount(entity.meetings)
    }

    /// A card's second line: "Last met 21 Dec", or that it is the user.
    static func detail(_ card: EntityCard) -> String? {
        if card.isSelf { return you }
        guard let last = card.lastMeeting else { return nil }
        guard card.entity.entityType == PeopleShow.person.rawValue else {
            return String(localized: "Last discussed \(SharedCopy.day(last.createdAt))")
        }
        return lastMet(last.createdAt)
    }
    static func todoCount(_ count: Int) -> String {
        count == 1 ? String(localized: "1 open to-do") : String(localized: "\(count) open to-dos")
    }
    static func late(_ count: Int) -> String { String(localized: "\(count) late") }

    /// "Works at Northbank · last met 21 Dec · 5 meetings · also “priya”".
    static func line(_ detail: EntityDetail, isSelf: Bool) -> String {
        let entity = detail.entity
        let isPerson = entity.entityType == PeopleShow.person.rawValue
        let who = isSelf ? you : detail.belongsTo.map { connection($0, of: entity) } ?? kind(entity.entityType)
        let last = detail.lastMeeting.map { meeting in
            let day = SharedCopy.day(meeting.createdAt)
            return isPerson ? String(localized: "last met \(day)") : String(localized: "last discussed \(day)")
        }
        let names = detail.otherNames.map { String(localized: "“\($0)”") }
        let also =
            names.isEmpty ? nil : String(localized: "also \(names.formatted(.list(type: .and, width: .narrow)))")
        return [who, isSelf ? nil : last, meetingCount(entity.meetings), also].compactMap(\.self)
            .joined(separator: MenuOption.factSeparator)
    }

    /// A page's ⋯ menu.
    static let more = String(localized: "More")
    static let thisIsMe = String(localized: "This Is Me")
    static let showInGraph = String(localized: "Show in Graph")
    static func openEntity(_ entity: Entity) -> String { String(localized: "Open \(entity.name)") }

    /// A page's sections.
    static let openTodos = String(localized: "Open To-dos")
    static func owesYou(_ entity: Entity) -> String { String(localized: "\(firstName(entity)) Owes You") }
    static func youOwe(_ entity: Entity) -> String { String(localized: "You Owe \(firstName(entity))") }
    private static func firstName(_ entity: Entity) -> String {
        entity.name.split(separator: " ").first.map(String.init) ?? entity.name
    }
    static let remembered = String(localized: "Remembered")
    static let connections = String(localized: "Connections")
    static let nothingOpen = String(localized: "Nothing Open")
    static func nothingOpenMessage(_ entity: Entity, isSelf: Bool) -> String {
        isSelf
            ? String(localized: "Your to-dos and meetings will show here.")
            : String(localized: "To-dos and meetings about \(entity.name) will show here.")
    }
    static func newest(_ count: Int) -> String { String(localized: "The newest \(count) are shown.") }

    /// A connection as a sentence: "Leads Q3 Launch", or from its other end "Dana Ortiz works with Priya Raman".
    static func connection(_ relation: EntityRelation, of entity: Entity) -> String {
        guard relation.outgoing else { return "\(relation.other) \(relation.relation) \(entity.name)" }
        return relation.relation.prefix(1).localizedUppercase + relation.relation.dropFirst() + " " + relation.other
    }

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
    static func lastMet(_ date: Date) -> String { String(localized: "Last met \(SharedCopy.day(date))") }
    /// A to-do of the user's own: "You · Yesterday".
    static func yours(_ due: String) -> String {
        due.isEmpty ? you : you + MenuOption.factSeparator + due
    }

    /// Which person the user is.
    static let you = String(localized: "You")
    static func isThisYou(_ guess: Entity) -> String { String(localized: "Is \(guess.name) you?") }
    static let whichIsYou = String(localized: "Which one is you?")
    static let whyWhoYouAre = String(localized: "Then Roci knows which to-dos are yours and which you’re waiting on.")
    static let someoneElse = String(localized: "Someone Else")
    static let thatsMe = String(localized: "That’s Me")

    /// A meeting's Related tab.
    static let related = String(localized: "Related")
    static let sharedMeetings = String(localized: "Meetings About the Same")
    static let similarMeetings = String(localized: "Similar Meetings")
    static let nothingRelated = String(localized: "Nothing Related Yet")
    static let nothingRelatedYet = String(
        localized: "The people and projects this meeting is about, and other meetings like it, appear here.")
    static let relatedFailed = String(localized: "Couldn’t load what this meeting relates to.")

    /// Settings › Personalization › Prompts.
    static let youInMeetings = String(localized: "You in Meetings")
    static let youInMeetingsDetail = String(localized: "Who you are when a meeting mentions you.")
    static let notChosen = String(localized: "Not chosen")
}
