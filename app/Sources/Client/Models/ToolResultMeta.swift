import Foundation

/// What a tool's result carries for the app only (snake_case JSON from the backend): citations, an image, a view,
/// the meetings a find returned.
public struct ToolResultMeta: Decodable, Sendable, Hashable {
    public struct MeetingCitation: Decodable, Sendable, Hashable {
        public var meetingId: String
        public var meetingTitle: String
        public var meetingAt: Int64
        public var excerpt: String
        public var score: Double
    }

    public struct DocumentCitation: Decodable, Sendable, Hashable {
        public var path: String
        public var name: String
        public var page: Int?
        public var excerpt: String
        public var score: Double
    }

    public struct FoundMeeting: Decodable, Sendable, Hashable {
        public var id: String
        public var title: String
        public var date: String
        public var snippet: String?
    }

    public struct GeneratedImage: Decodable, Sendable, Hashable {
        public var mediaType: String
        /// Its app path (`assets/…`).
        public var path: String
        public var alt: String
    }

    public var toolName: String
    public var executionMs: Int
    public var resultCount: Int?
    public var citations: [MeetingCitation]
    public var documentCitations: [DocumentCitation]
    public var image: GeneratedImage?
    public var view: ResultView?
    public var meetings: [FoundMeeting]
    public var revealedTools: [String]

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        toolName = try container.decodeIfPresent(String.self, forKey: .toolName) ?? ""
        executionMs = try container.decodeIfPresent(Int.self, forKey: .executionMs) ?? 0
        resultCount = try container.decodeIfPresent(Int.self, forKey: .resultCount)
        citations = (try? container.decodeIfPresent([MeetingCitation].self, forKey: .citations)) ?? []
        documentCitations = (try? container.decodeIfPresent([DocumentCitation].self, forKey: .documentCitations)) ?? []
        image = try? container.decodeIfPresent(GeneratedImage.self, forKey: .image)
        view = try? container.decodeIfPresent(ResultView.self, forKey: .view)
        meetings = (try? container.decodeIfPresent([FoundMeeting].self, forKey: .meetings)) ?? []
        revealedTools = (try? container.decodeIfPresent([String].self, forKey: .revealedTools)) ?? []
    }

    private enum CodingKeys: String, CodingKey {
        case toolName, executionMs, resultCount, citations, documentCitations, image, view, meetings, revealedTools
    }

    /// Decodes the backend's snake_case JSON.
    public static func decode(_ json: Any) -> ToolResultMeta? {
        guard JSONSerialization.isValidJSONObject(json), let data = try? JSONSerialization.data(withJSONObject: json)
        else { return nil }
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try? decoder.decode(ToolResultMeta.self, from: data)
    }
}
