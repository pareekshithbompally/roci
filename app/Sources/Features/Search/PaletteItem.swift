import Client
import UI

/// One row of the ⌘K palette: a meeting, chat or dictation to open, or a command.
public struct PaletteItem: ResultItem, Hashable, Sendable {
    public enum Action: Hashable, Sendable {
        case open(Destination)
        /// A dictation, open in place on the Dictations page.
        case openDictation(id: String)
        case newChat
        case toggleRecording
        case openSettings
    }

    public let id: String
    public let title: String
    /// The title's matched words, as UTF-8 byte ranges.
    public let titleRanges: [Range<Int>]
    /// A search hit's excerpt, and its matched words.
    public let detail: String?
    public let detailRanges: [Range<Int>]
    public let systemImage: String
    /// A command's keys, shown at the row's end.
    public let keys: [String]
    public let action: Action

    public init(
        id: String, title: String, titleRanges: [Range<Int>] = [], detail: String? = nil,
        detailRanges: [Range<Int>] = [], systemImage: String, keys: [String] = [], action: Action
    ) {
        self.id = id
        self.title = title
        self.titleRanges = titleRanges
        self.detail = detail
        self.detailRanges = detailRanges
        self.systemImage = systemImage
        self.keys = keys
        self.action = action
    }
}
