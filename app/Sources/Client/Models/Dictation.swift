import Foundation

public struct Dictation: Sendable, Hashable, Identifiable {
    public var id: String
    public var text: String
    public var createdAt: Date
    public var durationMs: Int?
    /// The model that wrote it; nil when none was stored.
    public var model: ModelCredit?

    public init(
        id: String,
        text: String,
        createdAt: Date,
        durationMs: Int? = nil,
        model: ModelCredit? = nil
    ) {
        self.id = id
        self.text = text
        self.createdAt = createdAt
        self.durationMs = durationMs
        self.model = model
    }
}
