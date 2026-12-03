import Foundation

public struct Attendee: Sendable, Hashable {
    public var name: String?
    public var email: String?
    public var status: String
    public var isOrganizer: Bool
    public var isCurrentUser: Bool?

    public init(
        name: String? = nil,
        email: String? = nil,
        status: String,
        isOrganizer: Bool,
        isCurrentUser: Bool? = nil
    ) {
        self.name = name
        self.email = email
        self.status = status
        self.isOrganizer = isOrganizer
        self.isCurrentUser = isCurrentUser
    }
}
