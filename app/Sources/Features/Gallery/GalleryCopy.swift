import Client
import Foundation

/// Every word the Gallery shows.
enum GalleryCopy {
    static let title = String(localized: "Gallery")
    static let kindLabel = String(localized: "Kind")
    static let loadFailed = String(localized: "Couldn’t load the gallery")
    static let deleteFailed = String(localized: "Couldn’t delete the recording")
    static let noMatch = String(localized: "Nothing here")
    static let openChat = String(localized: "Open Chat")
    static let quickLook = String(localized: "Quick Look")
    static let copy = String(localized: "Copy")
    static let copyText = String(localized: "Copy Text")
    static let share = String(localized: "Share…")
    static let showInFinder = String(localized: "Show in Finder")
    static let more = String(localized: "More")
    static let delete = String(localized: "Delete")
    static let deleteQuestion = String(localized: "Delete this recording?")
    static let deleteMessage = String(localized: "Its audio is deleted from this Mac.")

    /// The list's columns (Audio).
    static let wordsColumn = String(localized: "Words")
    static let lengthColumn = String(localized: "Length")
    static let timeColumn = String(localized: "Time")

    /// A folder's name in the Kind menu.
    static func kind(_ kind: GalleryKind) -> String {
        switch kind {
        case .image: String(localized: "Images")
        case .speech: String(localized: "Audio")
        }
    }

    /// A folder's empty state: its title and what fills it.
    static func empty(_ kind: GalleryKind) -> (title: String, message: String) {
        switch kind {
        case .image: (String(localized: "No images yet"), String(localized: "Images you make in chat appear here."))
        case .speech:
            (String(localized: "No recordings yet"), String(localized: "Replies you save from Read Aloud appear here."))
        }
    }

    /// How many a folder holds ("128 images"); empty while it holds none.
    static func count(_ count: Int, kind: GalleryKind) -> String {
        guard count > 0 else { return "" }
        return switch kind {
        case .image: String(localized: "\(count) images")
        case .speech: String(localized: "\(count) recordings")
        }
    }

    /// A recording's length ("0:42"); empty when it has none.
    static func length(_ item: GalleryItem) -> String {
        guard let seconds = item.durationSeconds.map({ Int($0.rounded()) }) else { return "" }
        return String(format: "%d:%02d", seconds / 60, seconds % 60)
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
