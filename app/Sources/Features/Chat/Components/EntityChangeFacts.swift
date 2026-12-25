import Client
import SwiftUI
import UI

/// What a proposed card says, or only what a change does to it, then why.
struct EntityChangeFacts: View {
    let change: EntityChange

    var body: some View {
        if let sentence {
            quiet(sentence)
        } else {
            ForEach(changed, id: \.label) { CardFact($0.label, $0.value) }
        }
        if let reason = change.reason { quiet(reason) }
    }

    private func quiet(_ text: String) -> some View {
        Text(text).font(Typography.callout).foregroundStyle(Palette.secondaryText)
            .fixedSize(horizontal: false, vertical: true)
    }

    /// A change that is no field of the card: a removal, a name linked, another card combined.
    private var sentence: String? {
        let name = change.profile.name
        if change.action == .delete { return PeopleCopy.removeMessage(name, memories: change.memoryCount) }
        if let heard = change.heard { return PeopleCopy.links(heard.name, in: heard.meeting.title, to: name) }
        return change.combined.map { PeopleCopy.combines($0, into: name) }
    }

    private var changed: [(label: String, value: String)] {
        let before = Self.list(change.original ?? EntityProfile(), change.entityType)
        return zip(Self.list(change.profile, change.entityType), before).compactMap { now, was in
            guard now.value != was.value else { return nil }
            // A new card is already headed by its name.
            if change.original == nil, now.label == PeopleCopy.name { return nil }
            return (now.label, now.value.isEmpty ? PeopleCopy.removed : now.value)
        }
    }

    private static func list(_ profile: EntityProfile, _ entityType: String) -> [(label: String, value: String)] {
        let isPerson = entityType == PeopleShow.person.rawValue
        return [
            (PeopleCopy.name, profile.name),
            (PeopleCopy.alsoCalled, PeopleCopy.list(profile.otherNames)),
            (PeopleCopy.email, PeopleCopy.list(profile.emails)),
            (isPerson ? PeopleCopy.worksAt : PeopleCopy.organization, profile.organization ?? ""),
            (PeopleCopy.role, profile.role ?? ""),
            (PeopleCopy.about, profile.about ?? ""),
        ]
    }
}
