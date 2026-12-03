import Foundation

public struct LiveText: Sendable, Hashable {
    public var committed: String
    public var tentative: String

    public init(
        committed: String,
        tentative: String
    ) {
        self.committed = committed
        self.tentative = tentative
    }
}
