import Foundation

/// One settings change on a proposal's card.
public struct SettingChange: Sendable, Hashable {
    /// A key an MCP server needs, by name.
    public struct NeededKey: Sendable, Hashable {
        public var name: String
        /// The message had it, or it is saved already: nothing to type.
        public var held: Bool

        public init(name: String, held: Bool) {
            self.name = name
            self.held = held
        }
    }

    /// The Settings section it is in (`personalization`, `mcp_servers`, …).
    public var section: String
    public var label: String
    /// The values as the card shows them; nil: nothing there.
    public var before: String?
    public var after: String?
    /// What an MCP server runs or connects to, in full.
    public var runs: String?
    public var needs: [NeededKey]
    public var canUndo: Bool
    public var leftOut: Bool

    public init(
        section: String, label: String, before: String? = nil, after: String? = nil, runs: String? = nil,
        needs: [NeededKey] = [], canUndo: Bool = true, leftOut: Bool = false
    ) {
        self.section = section
        self.label = label
        self.before = before
        self.after = after
        self.runs = runs
        self.needs = needs
        self.canUndo = canUndo
        self.leftOut = leftOut
    }
}
