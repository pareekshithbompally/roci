import Foundation

/// An Apple app a chat tool works in.
public enum AppleApp: Sendable, Hashable {
    case notes, calendar
}

/// What a chat tool did in an Apple app, shown as a card.
public enum AppleResult: Sendable, Hashable {
    case noteSaved(id: String, title: String)
    /// The person edited the note since it was written: it was left as it is.
    case noteEdited(id: String, title: String)
    /// The events between two times.
    case events(start: Date, end: Date, [CalendarEvent])
    /// macOS doesn't let the app use it.
    case accessOff(AppleApp)
}
