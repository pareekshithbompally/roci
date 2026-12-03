import Foundation

public struct HexModel: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var installed: Bool

    public init(
        id: String,
        name: String,
        installed: Bool
    ) {
        self.id = id
        self.name = name
        self.installed = installed
    }
}
