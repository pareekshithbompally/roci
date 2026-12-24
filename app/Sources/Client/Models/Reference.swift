/// Something a question names with "@": what it is, which one, and its name when it was picked.
public struct Reference: Sendable, Hashable {
    /// What it points to: `tool` is one of the app's own, `app` a connected MCP server, `entity` a person,
    /// organization or project.
    public enum Kind: String, Sendable, Hashable, CaseIterable {
        case skill, tool, app, meeting, entity, file, chat
    }

    public var kind: Kind
    /// Its id; a tool's or app's name, a file's app path.
    public var id: String
    public var label: String

    public init(kind: Kind, id: String, label: String) {
        self.kind = kind
        self.id = id
        self.label = label
    }
}

/// A reference as a message carries it.
public struct SentReference: Sendable, Hashable {
    public var reference: Reference
    /// Its label's place in the message's text; nil for one beside the text.
    public var range: TextRange?
    /// A file goes to the model whole instead of being looked up as needed.
    public var sendWhole: Bool

    public init(_ reference: Reference, range: TextRange? = nil, sendWhole: Bool = false) {
        self.reference = reference
        self.range = range
        self.sendWhole = sendWhole
    }
}

/// A message's reference as the chat shows it.
public struct ShownReference: Sendable, Hashable, Identifiable {
    public var sent: SentReference
    /// An entity's type or a file's media type; empty for the rest.
    public var sort: String
    /// What it points to was deleted since.
    public var isDeleted: Bool

    public var id: Reference { sent.reference }

    public init(_ sent: SentReference, sort: String = "", isDeleted: Bool = false) {
        self.sent = sent
        self.sort = sort
        self.isDeleted = isDeleted
    }
}
