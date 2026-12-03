import Foundation

public struct LocalServer: Sendable, Hashable, Identifiable {
    public var id: String
    public var baseUrl: String
    public var running: Bool
    public var models: [ListedModel]

    public init(
        id: String,
        baseUrl: String,
        running: Bool,
        models: [ListedModel]
    ) {
        self.id = id
        self.baseUrl = baseUrl
        self.running = running
        self.models = models
    }
}
