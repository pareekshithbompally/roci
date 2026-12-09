import Foundation

/// One line of the user's notes and the summary's filled-in text for it.
public struct FilledNote: Sendable, Hashable {
    public var note: String
    public var text: String

    public init(note: String, text: String) {
        self.note = note
        self.text = text
    }
}
