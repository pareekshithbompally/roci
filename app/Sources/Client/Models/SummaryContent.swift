import Foundation

/// A meeting summary's sections, as `MeetingSummary.data` stores them (the old app's camelCase JSON, ADR 0015).
public struct SummaryContent: Codable, Sendable, Hashable {
    public struct ActionItem: Codable, Sendable, Hashable {
        public var text: String
        public var owner: String?
        public var dueDate: String?

        public init(text: String, owner: String? = nil, dueDate: String? = nil) {
            self.text = text
            self.owner = owner
            self.dueDate = dueDate
        }
    }

    public var overview: String
    public var keyDiscussionPoints: [String]
    public var decisionsMade: [String]
    public var actionItems: [ActionItem]
    public var nextSteps: [String]
    /// The user's typed notes, each filled in from the transcript; only for meetings with typed notes.
    public var enhancedNotes: [String]?

    public init(
        overview: String = "", keyDiscussionPoints: [String] = [], decisionsMade: [String] = [],
        actionItems: [ActionItem] = [], nextSteps: [String] = [], enhancedNotes: [String]? = nil
    ) {
        self.overview = overview
        self.keyDiscussionPoints = keyDiscussionPoints
        self.decisionsMade = decisionsMade
        self.actionItems = actionItems
        self.nextSteps = nextSteps
        self.enhancedNotes = enhancedNotes
    }

    /// Missing sections read as empty, as the backend writes them.
    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        overview = try container.decodeIfPresent(String.self, forKey: .overview) ?? ""
        keyDiscussionPoints = try container.decodeIfPresent([String].self, forKey: .keyDiscussionPoints) ?? []
        decisionsMade = try container.decodeIfPresent([String].self, forKey: .decisionsMade) ?? []
        actionItems = try container.decodeIfPresent([ActionItem].self, forKey: .actionItems) ?? []
        nextSteps = try container.decodeIfPresent([String].self, forKey: .nextSteps) ?? []
        enhancedNotes = try container.decodeIfPresent([String].self, forKey: .enhancedNotes)
    }

    /// The JSON text `MeetingSummary.data` holds.
    public var json: String {
        (try? JSONEncoder().encode(self)).map { String(decoding: $0, as: UTF8.self) } ?? "{}"
    }
}

extension MeetingSummary {
    /// The structured sections; nil when `data` isn't a structured summary (the overview is then plain markdown).
    public var content: SummaryContent? {
        try? JSONDecoder().decode(SummaryContent.self, from: Data(data.utf8))
    }
}
