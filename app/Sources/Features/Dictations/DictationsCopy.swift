import Client
import Foundation

/// Every word the Dictations screen shows.
enum DictationsCopy {
    static let title = String(localized: "Dictations")
    static let empty = String(localized: "Dictations you make appear here.")
    static let search = String(localized: "Search dictations")
    static let noMatch = String(localized: "No dictations match")
    static let today = String(localized: "Today")
    static let yesterday = String(localized: "Yesterday")
    static let copy = String(localized: "Copy")
    static let delete = String(localized: "Delete")
    static let deleteQuestion = String(localized: "Delete this dictation?")
    static let deleteMessage = String(localized: "Its words are deleted from this Mac.")
    static let deleteFailed = String(localized: "Couldn’t delete the dictation")

    /// Day · length · model, under an open dictation (P433).
    static func facts(_ dictation: Dictation) -> String {
        var parts = [dictation.createdAt.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated))]
        if let ms = dictation.durationMs {
            let seconds = ms / 1000
            parts.append(String(format: "%d:%02d", seconds / 60, seconds % 60))
        }
        if let model = dictation.model, !model.isEmpty { parts.append(model) }
        return parts.joined(separator: " · ")
    }
}
