import Client
import SwiftUI
import UI

/// What a proposed card says, or only what an update changes on it.
struct EntityChangeFacts: View {
    let change: EntityChange

    var body: some View {
        if let combined = change.combined {
            Text(PeopleCopy.combines(combined, into: change.profile.name))
                .font(Typography.callout).foregroundStyle(Palette.secondaryText)
        } else {
            ForEach(changed, id: \.label) { CardFact($0.label, $0.value) }
        }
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
