import Foundation

public struct Provider: Sendable, Hashable {
    public var provider: String
    public var active: Bool
    public var apiKey: String?
    public var baseUrl: String?
    public var data: String?
    public var updatedAt: Date

    public init(
        provider: String,
        active: Bool,
        apiKey: String? = nil,
        baseUrl: String? = nil,
        data: String? = nil,
        updatedAt: Date
    ) {
        self.provider = provider
        self.active = active
        self.apiKey = apiKey
        self.baseUrl = baseUrl
        self.data = data
        self.updatedAt = updatedAt
    }
}
