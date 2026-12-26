import Foundation

/// A device paired with this computer.
public struct PairedDevice: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var pairedAt: Date
    public var lastSeenAt: Date

    public init(id: String, name: String, pairedAt: Date, lastSeenAt: Date) {
        self.id = id
        self.name = name
        self.pairedAt = pairedAt
        self.lastSeenAt = lastSeenAt
    }
}
