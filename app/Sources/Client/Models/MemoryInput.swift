import Foundation

public struct MemoryInput: Sendable, Hashable {
    public var id: String?
    public var text: String
    public var source: String
    public var about: EntityRef?
    public var pinned: Bool

    public init(
        id: String? = nil,
        text: String,
        source: String,
        about: EntityRef? = nil,
        pinned: Bool
    ) {
        self.id = id
        self.text = text
        self.source = source
        self.about = about
        self.pinned = pinned
    }
}
