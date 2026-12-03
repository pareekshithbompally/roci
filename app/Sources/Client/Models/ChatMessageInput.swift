import Foundation

public struct ChatMessageInput: Sendable, Hashable, Identifiable {
    public var id: String
    public var role: String
    public var text: String
    public var provider: String?
    public var model: String?
    public var data: String?
    public var createdAt: Date

    public init(
        id: String,
        role: String,
        text: String,
        provider: String? = nil,
        model: String? = nil,
        data: String? = nil,
        createdAt: Date
    ) {
        self.id = id
        self.role = role
        self.text = text
        self.provider = provider
        self.model = model
        self.data = data
        self.createdAt = createdAt
    }
}
