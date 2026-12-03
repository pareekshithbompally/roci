import Foundation

public struct SavedModel: Sendable, Hashable, Identifiable {
    public var id: String
    public var name: String?
    public var displayName: String?
    public var reported: ModelReport?
    public var overrides: ModelOverrides?
    public var price: SavedPrice?
    public var rest: String

    public init(
        id: String,
        name: String? = nil,
        displayName: String? = nil,
        reported: ModelReport? = nil,
        overrides: ModelOverrides? = nil,
        price: SavedPrice? = nil,
        rest: String
    ) {
        self.id = id
        self.name = name
        self.displayName = displayName
        self.reported = reported
        self.overrides = overrides
        self.price = price
        self.rest = rest
    }
}
