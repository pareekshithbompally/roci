import Foundation

/// One piece of a chat message, in order.
public enum ChatPart: Sendable, Hashable {
    case text(String)
    case reasoning(String)
    case tool(ToolCall)
    case source(WebSource)
    /// The meetings @-mentioned with a question, by id.
    case mentions([String])
    /// A file sent with a question.
    case file(AttachedFile)
}
