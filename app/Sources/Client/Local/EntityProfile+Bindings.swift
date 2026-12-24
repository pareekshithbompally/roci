import Bindings
import Foundation

extension EntityProfile {
    init(_ value: Bindings.EntityProfile) {
        self.init(
            name: value.name, otherNames: value.otherNames, emails: value.emails, organization: value.organization,
            role: value.role, about: value.about)
    }

    var bindings: Bindings.EntityProfile {
        .init(
            name: name, otherNames: otherNames, emails: emails, organization: organization, role: role, about: about)
    }
}

extension EntityEdit {
    var bindings: Bindings.EntityEdit {
        .init(id: id, entityType: entityType, profile: profile.bindings, isSelf: isSelf, combine: combine)
    }
}

extension SavedEntity {
    init(_ value: Bindings.SavedEntity) {
        switch value {
        case .saved(let id): self = .saved(id: id)
        case .known(let others): self = .known(others.map(Entity.init))
        }
    }
}

extension EntityChange {
    init(_ value: Bindings.EntityChange) {
        self.init(
            id: value.id, entityType: value.entityType, profile: EntityProfile(value.profile),
            original: value.original.map(EntityProfile.init), isSelf: value.isSelf, combined: value.combined)
    }
}
