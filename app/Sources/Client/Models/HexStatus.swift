import Foundation

public struct HexStatus: Sendable, Hashable {
    public var running: Bool
    public var models: [HexModel]

    public init(
        running: Bool,
        models: [HexModel]
    ) {
        self.running = running
        self.models = models
    }
}
