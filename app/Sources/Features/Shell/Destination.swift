import SwiftUI
import UI

/// What the main window shows.
public enum Destination: Hashable, Sendable {
    /// A new chat: the composer, ready to start one.
    case newChat
    case chat(id: String)
    case meeting(id: String)
    /// A document in Knowledge, by its app path; opened at `place` when given (a source's), which `KnowledgeViewModel` keeps.
    case document(path: String, place: DocumentPlace? = nil)
    /// Agenda, on one of its tabs.
    case agenda(AgendaTab)
    /// A person, organization or project: pushed over where its name was clicked.
    case entity(id: String)
    case routines
    /// A routine: pushed over the list.
    case routine(id: String)
    /// A routine run's result, by its chat: pushed over where it was opened (its routine, the Overview).
    case result(chatId: String)
    case knowledge
    case library
    /// An image, by its app path (its asset's key): pushed over where it was opened (the Gallery, a chat).
    case image(path: String)
    /// An artifact, by its app path: pushed over where it was opened (the Gallery, a chat).
    case artifact(path: String)
    case dictations

    /// What the page shows, wherever in it: a document's place is left out.
    var item: Destination {
        if case .document(let path, _) = self { .document(path: path) } else { self }
    }

    /// A page pushed over the screen it was opened from (Back returns there): a document, an image, an artifact, a person,
    /// a routine, a result.
    public var isPushed: Bool {
        switch self {
        case .document, .image, .artifact, .entity, .routine, .result: true
        default: false
        }
    }

    /// The saved chat it shows, as a chat or as a result.
    var chatId: String? {
        switch self {
        case .chat(let id), .result(chatId: let id): id
        default: nil
        }
    }

    /// Under the sidebar's Agenda row: one of its tabs, or a person pushed over People.
    public var isAgenda: Bool {
        if case .agenda = section { true } else { false }
    }

    /// The screen under it, its row selected: a document's is Knowledge, an image's the Gallery, a person's People.
    public var section: Destination {
        switch self {
        case .document: .knowledge
        case .image, .artifact: .library
        case .entity: .agenda(.people)
        case .routine, .result: .routines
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
