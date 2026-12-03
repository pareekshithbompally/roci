import Foundation

public struct Voice: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String
    public var detail: String?

    public init(
        id: String,
        name: String,
        detail: String? = nil
    ) {
        self.id = id
        self.name = name
        self.detail = detail
    }
}
