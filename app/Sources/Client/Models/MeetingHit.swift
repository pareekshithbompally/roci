import Foundation

public struct MeetingHit: Sendable, Hashable {
    public var meetingId: String
    public var meetingTitle: String
    public var chunkText: String
    public var chunkType: String
    public var score: Double
    public var createdAt: Date

    public init(
        meetingId: String,
        meetingTitle: String,
        chunkText: String,
        chunkType: String,
        score: Double,
        createdAt: Date
    ) {
        self.meetingId = meetingId
        self.meetingTitle = meetingTitle
        self.chunkText = chunkText
        self.chunkType = chunkType
        self.score = score
        self.createdAt = createdAt
    }
}
