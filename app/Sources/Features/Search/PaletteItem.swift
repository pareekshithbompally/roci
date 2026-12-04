import Client

/// One row of the ⌘K palette: a meeting or chat to open, or a command.
public struct PaletteItem: Identifiable, Hashable, Sendable {
    public enum Action: Hashable, Sendable {
        case open(Destination)
        case newChat
        case toggleRecording
        case openSettings
    }

    public let id: String
    public let title: String
    public let detail: String?
    public let systemImage: String
    /// A command's keys, shown at the row's end.
    public let keys: [String]
    public let action: Action

    public init(
        id: String, title: String, detail: String? = nil, systemImage: String, keys: [String] = [], action: Action
    ) {
        self.id = id
        self.title = title
        self.detail = detail
        self.systemImage = systemImage
        self.keys = keys
        self.action = action
    }
}
