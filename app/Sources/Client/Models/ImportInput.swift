import Foundation

/// A meeting made from a file: a WAV recording (convert other audio first) or a transcript's text.
public struct ImportInput: Sendable, Hashable {
    public var title: String
    public var audioPath: String?
    public var transcript: String?
    public var createdAt: Date?

    public init(title: String, audioPath: String? = nil, transcript: String? = nil, createdAt: Date? = nil) {
        self.title = title
        self.audioPath = audioPath
        self.transcript = transcript
        self.createdAt = createdAt
    }
}
