import Client
import Foundation
import UI

/// Every word the Gallery shows.
enum GalleryCopy {
    static let title = String(localized: "Gallery")
    static let kindLabel = String(localized: "Kind")
    static let loadFailed = String(localized: "Couldn’t load the gallery")
    static let deleteFailed = String(localized: "Couldn’t delete it. Nothing was removed.")
    static let noMatch = String(localized: "Nothing here")
    static let openChat = String(localized: "Open Chat")
    static let copyText = String(localized: "Copy Text")
    static let more = String(localized: "More")
    static let from = String(localized: "From")
    static let voice = String(localized: "Voice")
    static let made = String(localized: "Made")

    /// Delete's question: an image, a recording or an artifact.
    static func deleteQuestion(_ item: GalleryItem) -> String {
        switch item.kind {
        case .image: String(localized: "Delete this image?")
        case .audio: String(localized: "Delete this recording?")
        case .artifact: String(localized: "Delete this artifact?")
        }
    }

    /// What Delete takes: the file, and where it came from in a chat, that it shows as removed there.
    static func deleteMessage(_ item: GalleryItem) -> String {
        item.chatId == nil
            ? String(localized: "It’s deleted from this Mac.")
            : String(localized: "It’s deleted from this Mac, and its chat shows it as removed.")
    }

    /// A folder's name on the toolbar's Images | Audio | Artifacts switch.
    static func kind(_ kind: GalleryKind) -> String {
        switch kind {
        case .image: String(localized: "Images")
        case .audio: String(localized: "Audio")
        case .artifact: String(localized: "Artifacts")
        }
    }

    static let titleColumn = String(localized: "Title")
    static let tagsColumn = String(localized: "Tags")
    static let chatColumn = String(localized: "Chat")
    static let tagFilter = String(localized: "Tag")
    static let allTags = String(localized: "All")
    static let open = String(localized: "Open")

    /// A folder's empty state: its title and what fills it.
    static func empty(_ kind: GalleryKind) -> (title: String, message: String) {
        switch kind {
        case .image: (String(localized: "No images yet"), String(localized: "Images you make in chat appear here."))
        case .audio:
            (
                String(localized: "No recordings yet"),
                String(localized: "Audio made in chat and replies saved from Read Aloud appear here.")
            )
        case .artifact:
            (
                String(localized: "No artifacts yet"),
                String(localized: "Interactive pages made in chat appear here.")
            )
        }
    }

    /// How many a folder holds ("128 images"); empty while it holds none.
    static func count(_ count: Int, kind: GalleryKind) -> String {
        guard count > 0 else { return "" }
        return switch kind {
        case .image: String(localized: "\(count) images")
        case .audio: String(localized: "\(count) recordings")
        case .artifact: String(localized: "\(count) artifacts")
        }
    }

    /// A recording's length ("0:42"); empty when it has none.
    static func length(_ item: GalleryItem) -> String {
        guard let seconds = item.durationSeconds.map({ Int($0.rounded()) }) else { return "" }
        return String(format: "%d:%02d", seconds / 60, seconds % 60)
    }

    /// A recording's details: the chat it came from, the voice that spoke it, and when it was made.
    static func facts(_ item: GalleryItem) -> [Fact] {
        let entries: [(String, String?)] = [
            (from, item.chatTitle), (voice, item.voice),
            (made, item.createdAt.formatted(date: .abbreviated, time: .shortened)),
        ]
        return entries.compactMap { label, value in value.map { Fact(label, $0) } }
    }

    /// An image's facts under its prompt ("16:9 · Wed 9 Dec, 14:02").
    static func facts(_ item: GalleryItem) -> String {
        let made = item.createdAt.formatted(date: .abbreviated, time: .shortened)
        guard let ratio = item.image?.aspectRatio, !ratio.isEmpty else { return made }
        return "\(ratio) · \(made)"
    }

    /// An image's name for its page and for VoiceOver: its prompt, else "Image".
    static func name(_ item: GalleryItem) -> String {
        guard let prompt = item.image?.prompt, !prompt.isEmpty else { return String(localized: "Image") }
        return prompt
    }
}
