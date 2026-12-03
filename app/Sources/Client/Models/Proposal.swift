import Foundation

/// What a to-do or memory approval proposes (`ApprovalRequest.proposalJson`).
public struct Proposal: Decodable, Sendable, Hashable {
    /// `todo` or `memory`.
    public var kind: String
    /// `create`, `update`, `delete` (to-do) or `forget` (memory).
    public var action: String
    public var text: String
    public var originalText: String?
    public var dueDate: String?
    public var owner: String?
    public var done: Bool?
    public var meetingTitle: String?
    /// A memory's subject: its kind and name.
    public var about: [String]?

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        kind = try container.decode(String.self, forKey: .kind)
        action = try container.decode(String.self, forKey: .action)
        text = try container.decodeIfPresent(String.self, forKey: .text) ?? ""
        originalText = try container.decodeIfPresent(String.self, forKey: .originalText)
        dueDate = try container.decodeIfPresent(String.self, forKey: .dueDate)
        owner = try container.decodeIfPresent(String.self, forKey: .owner)
        done = try container.decodeIfPresent(Bool.self, forKey: .done)
        meetingTitle = try container.decodeIfPresent(String.self, forKey: .meetingTitle)
        about = try? container.decodeIfPresent([String].self, forKey: .about)
    }

    private enum CodingKeys: String, CodingKey {
        case kind, action, text, originalText = "original_text", dueDate = "due_date", owner, done
        case meetingTitle = "meeting_title", about
    }
}

extension ApprovalRequest {
    public var proposal: Proposal? {
        try? JSONDecoder().decode(Proposal.self, from: Data(proposalJson.utf8))
    }
}
