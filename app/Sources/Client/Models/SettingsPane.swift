/// The panes of Settings, in the order the sidebar shows them.
public enum SettingsPane: String, Sendable, Hashable, CaseIterable, Identifiable {
    /// The user's own card.
    case you
    case general
    case recording
    case notifications
    case integrations
    case phone
    case shortcuts
    case providers
    case defaultModels
    case personalization
    case mcp
    case storage
    case usage
    case about

    public var id: String { rawValue }
}
