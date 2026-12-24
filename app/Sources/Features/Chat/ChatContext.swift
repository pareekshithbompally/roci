import Client
import UI

/// What a chat is about: the page Ask was opened on. Its composer starts at the bottom with it attached, no landing.
public struct ChatContext: Hashable, Sendable {
    let item: ShownReference
    /// The composer's hint.
    let placeholder: String

    /// Its name, as the panel's title gives it.
    var title: String { item.title }

    static func meeting(id: String, title: String) -> ChatContext {
        ChatContext(
            item: ShownReference(.meeting, id: id, label: title),
            placeholder: String(localized: "Ask about this meeting…"))
    }

    static func entity(_ entity: Entity) -> ChatContext {
        ChatContext(
            item: ShownReference(.entity, id: entity.id, label: entity.name, sort: entity.entityType),
            placeholder: String(localized: "Ask about \(entity.name)…"))
    }

    static func document(_ file: KnowledgeFile) -> ChatContext {
        ChatContext(
            item: ShownReference(.file, id: file.path, label: file.name, sort: file.mediaType),
            placeholder: String(localized: "Ask about this document…"))
    }
}
