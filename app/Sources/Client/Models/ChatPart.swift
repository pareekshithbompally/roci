import Foundation

/// One piece of a chat message, in order.
public enum ChatPart: Sendable, Hashable {
    case text(String)
    case reasoning(String)
    case tool(ToolCall)
    case source(WebSource)
    /// The meetings, people and projects attached to a question, by id.
    case mentions(meetings: [String], entities: [String])
    /// A file sent with a question.
    case file(AttachedFile)
}
