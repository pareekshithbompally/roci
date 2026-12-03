import Foundation

public struct Asset: Sendable, Hashable, Identifiable {
    public var id: String
    public var kind: String
    public var path: String
    public var previewPath: String?
    public var meetingId: String?
    public var chatId: String?
    public var durationSeconds: Double?
    public var meta: String?
    public var createdAt: Date

    public init(
        id: String,
        kind: String,
        path: String,
        previewPath: String? = nil,
        meetingId: String? = nil,
        chatId: String? = nil,
        durationSeconds: Double? = nil,
        meta: String? = nil,
        createdAt: Date
    ) {
        self.id = id
        self.kind = kind
        self.path = path
        self.previewPath = previewPath
        self.meetingId = meetingId
        self.chatId = chatId
        self.durationSeconds = durationSeconds
        self.meta = meta
        self.createdAt = createdAt
    }
}
