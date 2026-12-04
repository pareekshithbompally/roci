import Client

/// The symbol a meeting or chat is shown with, wherever it is listed (sidebar, search, chips): one source, so every
/// list agrees (docs/design-system.md §5).
public enum SessionSymbol {
    public static let meeting = "waveform"
    public static let chat = "bubble.left"

    public static func of(_ kind: ItemKind) -> String {
        kind == .meeting ? meeting : chat
    }

    public static func of(_ item: SessionItem) -> String {
        switch item {
        case .meeting: meeting
        case .chat: chat
        }
    }

    /// A search hit's symbol, by its source type (`meeting` or `chat`).
    public static func of(sourceType: String) -> String {
        sourceType == "meeting" ? meeting : chat
    }
}
