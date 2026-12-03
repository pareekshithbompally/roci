public struct OnDeviceTurn: Sendable, Hashable {
    public enum Role: Sendable, Hashable {
        case user
        case assistant
    }

    public var role: Role
    public var text: String

    public init(role: Role, text: String) {
        self.role = role
        self.text = text
    }
}
