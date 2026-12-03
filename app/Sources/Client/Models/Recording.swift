import Foundation

public struct Recording: Sendable, Hashable, Identifiable {
    public var id: String
    public var filename: String
    public var durationSeconds: Double?
    public var createdAt: Date

    public init(
        id: String,
        filename: String,
        durationSeconds: Double? = nil,
        createdAt: Date
    ) {
        self.id = id
        self.filename = filename
        self.durationSeconds = durationSeconds
        self.createdAt = createdAt
    }
}
