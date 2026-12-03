import Foundation

/// One timed piece of a transcript, as `Transcript.segments` stores it (camelCase JSON, ADR 0015).
public struct TranscriptSegment: Codable, Sendable, Hashable {
    public var text: String
    public var startSecond: Double
    public var endSecond: Double
    public var speaker: String?

    public init(text: String, startSecond: Double, endSecond: Double, speaker: String? = nil) {
        self.text = text
        self.startSecond = startSecond
        self.endSecond = endSecond
        self.speaker = speaker
    }
}

extension Transcript {
    /// The timed segments; empty when the transcript has none (plain text only).
    public var timedSegments: [TranscriptSegment] {
        guard let segments else { return [] }
        return (try? JSONDecoder().decode([TranscriptSegment].self, from: Data(segments.utf8))) ?? []
    }
}
