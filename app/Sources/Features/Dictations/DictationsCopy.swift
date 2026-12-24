import Client
import Foundation
import UI

/// Every word the Dictations screen shows.
enum DictationsCopy {
    static let title = String(localized: "Dictations")
    static let empty = String(localized: "Dictations you make appear here.")
    static let search = String(localized: "Search dictations")
    static let noMatch = String(localized: "No dictations match")
    static let copy = String(localized: "Copy")
    static let deleteQuestion = String(localized: "Delete this dictation?")
    static let deleteMessage = String(localized: "Its words are deleted from this Mac.")
    static let deleteFailed = String(localized: "Couldn’t delete the dictation")
    static let loadFailed = String(localized: "Couldn’t load the dictations")

    /// What a dictation's facts are called.
    static let lengthLabel = String(localized: "Length")
    static let modelLabel = String(localized: "Model")
    static let when = String(localized: "When")

    /// How many dictations are listed; "50+ dictations" while more pages wait.
    static func count(_ count: Int, more: Bool) -> String {
        more ? String(localized: "\(count)+ dictations") : String(localized: "\(count) dictations")
    }

    /// A dictation's details: when, how long, and the model that wrote it.
    static func facts(_ entry: DictationsViewModel.Entry) -> [Fact] {
        let when = Fact(Self.when, entry.at.formatted(date: .abbreviated, time: .shortened))
        let length = length(entry).isEmpty ? nil : Fact(lengthLabel, length(entry))
        let model = entry.dictation?.model.map { Fact(modelLabel, $0.label) }
        return [when, length, model].compactMap(\.self)
    }

    /// A dictation's length ("0:42"); empty when it has none.
    static func length(_ entry: DictationsViewModel.Entry) -> String {
        guard let ms = entry.dictation?.durationMs else { return "" }
        return SharedCopy.length(ms / 1000)
    }
}
