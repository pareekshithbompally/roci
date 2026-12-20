import SwiftUI

/// What the main window shows.
public enum Destination: Hashable, Sendable {
    /// A new chat: the composer, ready to start one.
    case newChat
    case chat(id: String)
    case meeting(id: String)
    /// A document in Knowledge, by its app path, at `page` when given (a citation's).
    case document(path: String, page: Int?)
    /// Agenda's first tab: what needs the user, the next meeting, the week and who owes them.
    case overview
    case todos
    case calendar
    /// People & Projects: everyone and everything the meetings mention.
    case people
    /// A person, organization or project: pushed over where its name was clicked.
    case entity(id: String)
    case knowledge
    case library
    /// An image, by its app path (its asset's key): pushed over where it was opened (the Gallery, a chat).
    case image(path: String)
    case dictations

    /// What the page shows, wherever in it: a document's page number is left out.
    var item: Destination {
        if case .document(let path, _) = self { .document(path: path, page: nil) } else { self }
    }

    /// A page pushed over the screen it was opened from (Back returns there): a document, an image, a person.
    public var isPushed: Bool {
        switch self {
        case .document, .image, .entity: true
        default: false
        }
    }

    /// Agenda's tabs, in order: each a screen of its own under the one sidebar row.
    public static let agenda: [Destination] = [.overview, .todos, .calendar, .people]

    /// Under the sidebar's Agenda row: one of its tabs, or a person pushed over People.
    public var isAgenda: Bool { Self.agenda.contains(section) }

    /// The screen under it, its row selected: a document's is Knowledge, an image's the Gallery, a person's People.
    public var section: Destination {
        switch self {
        case .document: .knowledge
        case .image: .library
        case .entity: .people
        default: self
        }
    }
}

extension EnvironmentValues {
    /// Opens a screen of the main window; the shell provides it. Without a shell above (a preview) it opens nothing.
    @Entry public var openDestination: @MainActor @Sendable (Destination) -> Void = { _ in }
    /// Save audio: speaks an answer and keeps it in Gallery › Audio; the shell provides it (a preview saves nothing).
    @Entry public var saveSpeech: @MainActor @Sendable (_ text: String) async -> Bool = { _ in false }
    /// Saves text (an answer) as a note in Knowledge; the shell provides it. Without a shell above it saves nothing.
    @Entry public var saveToKnowledge: @MainActor @Sendable (_ title: String, _ text: String) async -> Bool = { _, _ in
        false
    }
}
