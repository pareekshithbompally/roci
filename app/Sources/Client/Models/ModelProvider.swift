import Foundation

public struct ModelProvider: Sendable, Hashable {
    public var provider: String
    public var active: Bool
    public var apiKey: String?
    public var baseUrl: String?
    public var settings: [String]
    public var models: [SavedModel]
    public var serverApp: String?

    public init(
        provider: String,
        active: Bool,
        apiKey: String? = nil,
        baseUrl: String? = nil,
        settings: [String],
        models: [SavedModel],
        serverApp: String? = nil
    ) {
        self.provider = provider
        self.active = active
        self.apiKey = apiKey
        self.baseUrl = baseUrl
        self.settings = settings
        self.models = models
        self.serverApp = serverApp
    }
}
