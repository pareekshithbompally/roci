import Foundation

/// The link a new device pairs with, shown as a QR code: it works once, until `expiresAt`.
public struct PairingInvite: Sendable, Hashable {
    public var link: String
    public var expiresAt: Date

    public init(link: String, expiresAt: Date) {
        self.link = link
        self.expiresAt = expiresAt
    }
}
