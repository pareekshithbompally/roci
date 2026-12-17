import Foundation

/// Apple Notes (Automation), for the notes the backend writes and the chat reads. Calls block until Notes answers, off
/// the main thread, and throw `PlatformFailure`.
public protocol NotesStore: AnyObject, Sendable {
    /// Whether Notes may be used, asking the person while undecided.
    func requestAccess() async -> Bool
    /// Every note but locked and deleted ones.
    func notes() throws -> [AppleNote]
    /// Nil when it is gone or locked.
    func note(id: String) throws -> AppleNote?
    /// The note's content as Notes returns it; nil when it is gone or locked.
    func body(id: String) throws -> String?
    /// A new note in `folder`, made when missing; its id.
    func create(in folder: String, html: String) throws -> String
    func replace(id: String, html: String) throws
    /// Shows the note in Notes.
    func show(id: String) throws
    /// How a meeting's note is worded, in the person's language and locale.
    func wording(meetingId: String, createdAt: Date) -> NoteWording
}
