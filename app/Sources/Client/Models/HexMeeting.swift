import Foundation

public struct HexMeeting: Sendable, Hashable, Identifiable {
    public var id: String
    public var title: String
    public var timestampMs: Int
    public var durationMs: Int
    public var status: String
    public var inProgress: Bool

    public init(
        id: String,
        title: String,
        timestampMs: Int,
        durationMs: Int,
        status: String,
        inProgress: Bool
    ) {
        self.id = id
        self.title = title
        self.timestampMs = timestampMs
        self.durationMs = durationMs
        self.status = status
        self.inProgress = inProgress
    }
}
