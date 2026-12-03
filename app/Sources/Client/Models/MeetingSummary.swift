import Foundation

public struct MeetingSummary: Sendable, Hashable {
    public var overview: String
    public var data: String
    public var createdAt: Date
    public var updatedAt: Date

    public init(
        overview: String,
        data: String,
        createdAt: Date,
        updatedAt: Date
    ) {
        self.overview = overview
        self.data = data
        self.createdAt = createdAt
        self.updatedAt = updatedAt
    }
}
