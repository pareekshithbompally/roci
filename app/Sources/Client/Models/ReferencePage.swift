import Foundation

/// The groups "@" lists things in.
public enum ReferenceGroup: Sendable, Hashable, CaseIterable {
    case recent, skills, tools, meetings, people, files, chats
}

/// Whether a reference can be used in the next message, as Rust decides it.
public enum ReferenceState: Sendable, Hashable {
    case ready
    /// Off in the Tools menu: naming it uses it for this message.
    case offInTools
    case needsImageModel, memoryOff, notConnected, modelTakesNoTools, modelHasNoWebSearch
}

/// One thing "@" offers.
public struct ReferenceRow: Sendable, Hashable {
    public var reference: Reference
    /// A skill's description, an entity's type or a file's media type; empty for the rest.
    public var detail: String
    /// Where the words typed are in its label.
    public var labelRanges: [TextRange]
    /// When a meeting or file was made, or a chat last written in.
    public var at: Date?
    /// The meeting being recorded now.
    public var isLive: Bool
    public var state: ReferenceState

    public init(
        _ reference: Reference, detail: String = "", labelRanges: [TextRange] = [], at: Date? = nil,
        isLive: Bool = false, state: ReferenceState = .ready
    ) {
        self.reference = reference
        self.detail = detail
        self.labelRanges = labelRanges
        self.at = at
        self.isLive = isLive
        self.state = state
    }
}

/// What "@" shows now.
public struct ReferencePage: Sendable, Hashable {
    /// A group's rows; none while only its name is offered.
    public struct Section: Sendable, Hashable {
        public var group: ReferenceGroup
        public var rows: [ReferenceRow]

        public init(_ group: ReferenceGroup, rows: [ReferenceRow]) {
            self.group = group
            self.rows = rows
        }
    }

    public var sections: [Section]
    /// The open group has more rows after these.
    public var hasMore: Bool

    public init(sections: [Section], hasMore: Bool = false) {
        self.sections = sections
        self.hasMore = hasMore
    }
}
