import Foundation

/// One piece of a chat message, in order.
public enum ChatPart: Sendable, Hashable {
    case text(String)
    case reasoning(String)
    case tool(ToolCall)
    case source(WebSource)
    /// What a question names, in its text or beside it.
    case references([ShownReference])
    /// A file sent with a question.
    case file(AttachedFile)
}
