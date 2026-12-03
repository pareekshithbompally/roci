import Foundation

public struct AssetUsage: Sendable, Hashable {
    public var kind: String
    public var count: Int
    public var bytes: Int

    public init(
        kind: String,
        count: Int,
        bytes: Int
    ) {
        self.kind = kind
        self.count = count
        self.bytes = bytes
    }
}
