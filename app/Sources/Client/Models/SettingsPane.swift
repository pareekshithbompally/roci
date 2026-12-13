/// The panes of Settings, in the order the sidebar shows them.
public enum SettingsPane: String, Sendable, Hashable, CaseIterable, Identifiable {
    case providers
    case defaultModels
    case personalization
    case mcp
    case storage
    case usage
    case general
    case recording
    case notifications
    case integrations
    case shortcuts
    case about

    public var id: String { rawValue }
}
