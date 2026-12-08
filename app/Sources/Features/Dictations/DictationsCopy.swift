import Client
import Foundation

/// Every word the Dictations screen shows.
enum DictationsCopy {
    static let title = String(localized: "Dictations")
    static let empty = String(localized: "Dictations you make appear here.")
    static let search = String(localized: "Search dictations")
    static let noMatch = String(localized: "No dictations match")
    static let copy = String(localized: "Copy")
    static let delete = String(localized: "Delete")
    static let deleteQuestion = String(localized: "Delete this dictation?")
    static let deleteMessage = String(localized: "Its words are deleted from this Mac.")
    static let deleteFailed = String(localized: "Couldn’t delete the dictation")
    static let loadFailed = String(localized: "Couldn’t load the dictations")

    /// Day · length, under an open dictation; its model's badge follows (P433).
    static func facts(_ entry: DictationsViewModel.Entry) -> String {
        var parts = [entry.at.formatted(.dateTime.weekday(.abbreviated).day().month(.abbreviated))]
        if let ms = entry.dictation?.durationMs {
            let seconds = ms / 1000
            parts.append(String(format: "%d:%02d", seconds / 60, seconds % 60))
        }
        return parts.joined(separator: " · ")
    }
}
