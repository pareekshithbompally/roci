import Bindings
import Client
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
            action: Proposal.Action(value.action), id: value.id, entityType: value.entityType,
            profile: EntityProfile(value.profile), original: value.original.map(EntityProfile.init),
            isSelf: value.isSelf, combined: value.combined, heard: Heard(value),
            memoryCount: Int(value.memoryCount), reason: value.reason, leftOut: value.leftOut, problem: value.problem)
    }
}

extension EntityChange.Heard {
    init?(_ value: Bindings.EntityChange) {
        guard let name = value.heardName, let meeting = value.heardIn else { return nil }
        self.init(name: name, meeting: MeetingRef(meeting))
    }
}
