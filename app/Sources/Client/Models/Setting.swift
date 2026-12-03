import Foundation

public struct Setting: Sendable, Hashable {
    public var key: String
    public var value: String

    public init(
        key: String,
        value: String
    ) {
        self.key = key
        self.value = value
    }
}
