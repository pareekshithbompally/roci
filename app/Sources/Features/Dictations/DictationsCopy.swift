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

    /// The list's columns.
    static let wordsColumn = String(localized: "Words")
    static let lengthColumn = String(localized: "Length")
    static let modelColumn = String(localized: "Model")
    static let timeColumn = String(localized: "Time")

    /// How many dictations are listed; "50+ dictations" while more pages wait.
    static func count(_ count: Int, more: Bool) -> String {
        more ? String(localized: "\(count)+ dictations") : String(localized: "\(count) dictations")
    }

    /// A dictation's length ("0:42"); empty when it has none.
    static func length(_ entry: DictationsViewModel.Entry) -> String {
        guard let ms = entry.dictation?.durationMs else { return "" }
        let seconds = ms / 1000
        return String(format: "%d:%02d", seconds / 60, seconds % 60)
    }
}
