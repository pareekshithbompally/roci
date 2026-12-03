import Foundation

public struct IndexStats: Sendable, Hashable {
    public var indexedMeetings: Int
    public var indexedChats: Int
    public var transcriptPieces: Int
    public var chatPieces: Int

    public init(
        indexedMeetings: Int,
        indexedChats: Int,
        transcriptPieces: Int,
        chatPieces: Int
    ) {
        self.indexedMeetings = indexedMeetings
        self.indexedChats = indexedChats
        self.transcriptPieces = transcriptPieces
        self.chatPieces = chatPieces
    }
}
