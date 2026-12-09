import SwiftUI

/// What the main window shows.
public enum Destination: Hashable, Sendable {
    /// A new chat: the composer, ready to start one.
    case newChat
    case chat(id: String)
    case meeting(id: String)
    /// A document in Knowledge, by its app path, at `page` when given (a citation's).
    case document(path: String, page: Int?)
    case todos
    case calendar
    case knowledge
    case library
    /// An image in the Gallery, by its id: pushed over the Gallery, Back returns to it.
    case image(id: String)
    case dictations

    /// The sidebar row it is under: a document is Knowledge's, an image the Gallery's.
    public var section: Destination {
        switch self {
        case .document: .knowledge
        case .image: .library
        default: self
        }
    }
}

extension EnvironmentValues {
    /// Opens a screen of the main window; the shell provides it. Without a shell above (a preview) it opens nothing.
    @Entry public var openDestination: @MainActor @Sendable (Destination) -> Void = { _ in }
    /// Saves text (an answer) as a note in Knowledge; the shell provides it. Without a shell above it saves nothing.
    @Entry public var saveToKnowledge: @MainActor @Sendable (_ title: String, _ text: String) async -> Bool = { _, _ in
        false
    }
}
