import Foundation

public struct Transcript: Sendable, Hashable {
    public var text: String
    public var language: String?
    public var model: String?
    public var segments: String?
    public var createdAt: Date

    public init(
        text: String,
        language: String? = nil,
        model: String? = nil,
        segments: String? = nil,
        createdAt: Date
    ) {
        self.text = text
        self.language = language
        self.model = model
        self.segments = segments
        self.createdAt = createdAt
    }
}
