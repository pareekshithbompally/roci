import Foundation

public struct ProviderInput: Sendable, Hashable {
    public var provider: String
    public var active: Bool?
    public var apiKey: String?
    public var baseUrl: String?
    public var data: String?

    public init(
        provider: String,
        active: Bool? = nil,
        apiKey: String? = nil,
        baseUrl: String? = nil,
        data: String? = nil
    ) {
        self.provider = provider
        self.active = active
        self.apiKey = apiKey
        self.baseUrl = baseUrl
        self.data = data
    }
}
