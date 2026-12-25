import Client
import Foundation
import UI

/// Every word People & Projects shows, and what other screens say about a person, organization or project.
enum PeopleCopy {
    static let title = String(localized: "People & Projects")
    static let symbol = "person.2"
    static let empty = String(
        localized: "Guests of your calendar meetings appear here. You can also add a name from a meeting’s Related tab."
    )
    static let noMatch = String(localized: "Nothing matches.")
    static let search = String(localized: "Search People & Projects")
    static let loadFailed = String(localized: "Couldn’t load people and projects.")
    static let loading = String(localized: "Loading…")
    static let actionFailed = String(localized: "Couldn’t do that. Try again.")
    static let gone = String(localized: "This isn’t in People any more.")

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

    static func count(_ all: Int) -> String { String(localized: "\(all) in all") }
    /// The names meetings heard that are no one's card.
    static func waiting(_ count: Int) -> String {
        count == 1
            ? String(localized: "1 name from your meetings isn’t here.")
            : String(localized: "\(count) names from your meetings aren’t here.")
    }
    static let review = String(localized: "Review with Roci")
    static let reviewQuestion = String(
        localized:
            "Look at the names in my meetings that aren’t in People. Who should I add, and who is someone already there?"
    )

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

    /// A card's second line: "Engineer at Crestline", else "Last met 21 Dec".
    static func detail(_ card: EntityCard) -> String? {
        guard card.entity.entityType == PeopleShow.person.rawValue else {
            return card.lastMeeting.map { String(localized: "Last discussed \(SharedCopy.day($0.createdAt))") }
        }
        return work(role: card.role, organization: card.organization) ?? card.lastMeeting.map { lastMet($0.createdAt) }
    }
    static func todoCount(_ count: Int) -> String {
        count == 1 ? String(localized: "1 open to-do") : String(localized: "\(count) open to-dos")
    }
    static func late(_ count: Int) -> String { String(localized: "\(count) late") }

    /// "Engineer at Crestline · last met 21 Dec".
    static func line(_ detail: EntityDetail, isSelf: Bool) -> String {
        let (entity, profile) = (detail.entity, detail.profile)
        guard entity.entityType == PeopleShow.person.rawValue else {
            let last = detail.lastMeeting.map { String(localized: "last discussed \(SharedCopy.day($0.createdAt))") }
            let of = profile.organization.map { String(localized: "For \($0)") } ?? kind(entity.entityType)
            return [of, last].compactMap(\.self).joined(separator: MenuOption.factSeparator)
        }
        let work = work(role: profile.role, organization: profile.organization)
        if isSelf { return [you, work].compactMap(\.self).joined(separator: MenuOption.factSeparator) }
        let last = detail.lastMeeting.map { String(localized: "last met \(SharedCopy.day($0.createdAt))") }
        return [work ?? kind(entity.entityType), last].compactMap(\.self).joined(separator: MenuOption.factSeparator)
    }

    /// "Engineer at Crestline", or the one of them there is.
    static func work(role: String?, organization: String?) -> String? {
        switch (role, organization) {
        case (let role?, let organization?): String(localized: "\(role) at \(organization)")
        case (let role?, nil): role
        case (nil, let organization?): String(localized: "Works at \(organization)")
        case (nil, nil): nil
        }
    }

    /// A card's fields.
    static let edit = String(localized: "Edit")
    static let cancel = String(localized: "Cancel")
    static let done = String(localized: "Done")
    static let addDetails = String(localized: "Add Details")
    static let name = String(localized: "Name")
    static let alsoCalled = String(localized: "Also called")
    static let otherNames = String(localized: "Other names, with commas between")
    static let email = String(localized: "Email")
    static let emails = String(localized: "Addresses, with commas between")
    static let worksAt = String(localized: "Works at")
    static let organization = String(localized: "Organization")
    static let role = String(localized: "Role")
    static let rolePrompt = String(localized: "For example: Product lead")
    static let about = String(localized: "About")
    static let aboutPrompt = String(localized: "A line or two worth knowing")
    static func sameQuestion(_ known: [Entity]) -> String {
        let names = known.map(\.name).formatted(.list(type: .and))
        return String(localized: "You already have \(names). Is this the same?")
    }
    /// "Noor, NK".
    static func list(_ texts: [String]) -> String { texts.formatted(.list(type: .and, width: .narrow)) }
    static let removed = String(localized: "Removed")
    static func combines(_ other: String, into kept: String) -> String {
        String(localized: "Everything about \(other) moves to \(kept). This can’t be undone.")
    }
    static let sameMessage = String(localized: "Combining puts everything on one card. This can’t be undone.")

    /// A page's ⋯ menu.
    static let more = String(localized: "More")
    static let thisIsMe = String(localized: "This Is Me")
    static let showInGraph = String(localized: "Show in Graph")
    static func openEntity(_ entity: Entity) -> String { String(localized: "Open \(entity.name)") }

    /// A page's sections.
    static let yourTodos = String(localized: "Your to-dos")
    static let openTodos = String(localized: "Open to-dos")
    static func owesYou(_ entity: Entity) -> String { String(localized: "\(firstName(entity)) owes you") }
    static func youOwe(_ entity: Entity) -> String { String(localized: "You owe \(firstName(entity))") }
    private static func firstName(_ entity: Entity) -> String {
        entity.name.split(separator: " ").first.map(String.init) ?? entity.name
    }
    static let remembered = String(localized: "Remembered")
    static let connections = String(localized: "Connections")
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

    /// Remove from People….
    static let removeEllipsis = String(localized: "Remove from People…")
    static let remove = String(localized: "Remove")
    static func removeQuestion(_ entity: Entity) -> String { String(localized: "Remove \(entity.name) from People?") }
    static func removeMessage(_ name: String, memories: Int) -> String {
        switch memories {
        case 0: String(localized: "Your meetings keep the name \(name).")
        case 1: String(localized: "Your meetings keep the name \(name). 1 memory goes with the card.")
        default: String(localized: "Your meetings keep the name \(name). \(memories) memories go with the card.")
        }
    }

    /// Changes Roci suggests, on one card.
    static func changePeople(_ count: Int) -> String { String(localized: "\(count) Changes to People") }
    static func approve(_ count: Int) -> String { String(localized: "Approve \(count)") }
    static func changesSaved(_ count: Int) -> String {
        count == 1 ? String(localized: "1 change saved") : String(localized: "\(count) changes saved")
    }
    static func links(_ heard: String, in meeting: String, to name: String) -> String {
        String(localized: "“\(heard)” in “\(meeting)” is \(name).")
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
    static let alsoMentioned = String(localized: "Also mentioned")
    static let whyMentioned = String(localized: "Heard in this meeting, and not linked to anyone in People.")
    static let link = String(localized: "Link")
    static let linkTo = String(localized: "Link To…")
    static let addToPeople = String(localized: "Add to People")
    static func whoIs(_ heard: EntityRef) -> String { String(localized: "Who Is “\(heard.name)”?") }
    static func notThis(_ entity: Entity) -> String {
        switch entity.entityType {
        case "organization": String(localized: "Not This Organization")
        case "project": String(localized: "Not This Project")
        default: String(localized: "Not This Person")
        }
    }
    static let sharedMeetings = String(localized: "Meetings about the same")
    static let similarMeetings = String(localized: "Similar meetings")
    static let nothingRelated = String(localized: "Nothing Related Yet")
    static let nothingRelatedYet = String(
        localized: "The people and projects this meeting is about, and other meetings like it, appear here.")
    static let relatedFailed = String(localized: "Couldn’t load what this meeting relates to.")

    /// Settings › You.
    static let yourCard = String(localized: "Your card")
    static let whyYourCard = String(
        localized: "Roci uses this in chat and summaries, and to tell which guest, speaker and to-dos are you.")
    static let showYourPage = String(localized: "Show Your To-dos and Meetings")
}
