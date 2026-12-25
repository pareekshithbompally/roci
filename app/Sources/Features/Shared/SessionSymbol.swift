import Client

/// The one symbol for a meeting, chat, document, note, web page, person, organization, project, memory or skill, and for Knowledge, wherever it is listed (docs/design-system.md §5).
public enum SessionSymbol {
    public static let meeting = "waveform"
    public static let chat = "bubble.left"
    public static let dictation = "mic"
    public static let document = "doc.text"
    public static let note = "note.text"
    public static let web = "globe"
    public static let memory = "brain"
    public static let skill = "graduationcap"
    /// The place the user's own files are kept.
    public static let knowledge = "books.vertical"

    /// A file's symbol by its type: a note, a PDF, an image, a sound or video, or any other document.
    public static func of(mediaType: String, isNote: Bool = false) -> String {
        if isNote { return note }
        if mediaType == "application/pdf" { return "doc.richtext" }
        if mediaType.hasPrefix("image/") { return "photo" }
        if mediaType.hasPrefix("audio/") || mediaType.hasPrefix("video/") { return "play.rectangle" }
        return document
    }

    public static func of(_ kind: ItemKind) -> String {
        switch kind {
        case .meeting: meeting
        case .chat: chat
        case .dictation: dictation
        case .file: chat
        }
    }

    public static func of(_ entity: Entity) -> String { of(entityType: entity.entityType) }

    public static func of(entityType: String) -> String {
        switch entityType {
        case "organization": "building.2"
        case "project": "folder"
        default: "person"
        }
    }

    public static func of(_ item: SessionItem) -> String {
        switch item {
        case .meeting: meeting
        case .chat: chat
        }
    }
}
