import Foundation

/// What a card says about a person, organization or project.
public struct EntityProfile: Sendable, Hashable {
    public var name: String
    public var otherNames: [String]
    /// A person's.
    public var emails: [String]
    /// Where a person works, or whom a project is for.
    public var organization: String?
    /// A person's.
    public var role: String?
    public var about: String?

    public init(
        name: String = "", otherNames: [String] = [], emails: [String] = [], organization: String? = nil,
        role: String? = nil, about: String? = nil
    ) {
        self.name = name
        self.otherNames = otherNames
        self.emails = emails
        self.organization = organization
        self.role = role
        self.about = about
    }
}

/// A card as the user filled it in.
public struct EntityEdit: Sendable, Hashable {
    /// Nil: a new one (for the user's own card, the person they already are).
    public var id: String?
    public var entityType: String
    public var profile: EntityProfile
    public var isSelf: Bool
    /// Others known by one of these names are the same: combine them, for good.
    public var combine: Bool

    public init(id: String?, entityType: String, profile: EntityProfile, isSelf: Bool = false, combine: Bool = false) {
        self.id = id
        self.entityType = entityType
        self.profile = profile
        self.isSelf = isSelf
        self.combine = combine
    }
}

/// What came of saving a card.
public enum SavedEntity: Sendable, Hashable {
    case saved(id: String)
    /// Nothing was saved: these others go by one of its names.
    case known([Entity])
}

/// A card as a proposal leaves it.
public struct EntityChange: Sendable, Hashable {
    /// Its page; nil for one not there yet.
    public var id: String?
    public var entityType: String
    public var profile: EntityProfile
    /// The card before an update.
    public var original: EntityProfile?
    public var isSelf: Bool
    /// The one combined into it.
    public var combined: String?

    public init(
        id: String? = nil, entityType: String, profile: EntityProfile, original: EntityProfile? = nil,
        isSelf: Bool = false, combined: String? = nil
    ) {
        self.id = id
        self.entityType = entityType
        self.profile = profile
        self.original = original
        self.isSelf = isSelf
        self.combined = combined
    }
}
