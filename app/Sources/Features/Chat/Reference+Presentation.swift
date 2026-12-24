import Client
import Foundation
import UI

extension Reference {
    /// Its line symbol; `sort` as a `ShownReference` has it.
    func symbol(sort: String) -> String {
        switch kind {
        case .skill: SkillsCopy.symbol
        case .tool: ToolCallTitle.symbol(tool: id)
        case .app: ToolCallTitle.mcpSymbol
        case .meeting: SessionSymbol.meeting
        case .entity: SessionSymbol.of(entityType: sort)
        case .file: SessionSymbol.of(mediaType: sort)
        case .chat: SessionSymbol.chat
        }
    }

    /// Its page; none for what is used, not read.
    var destination: Destination? {
        switch kind {
        case .meeting: .meeting(id: id)
        case .entity: .entity(id: id)
        case .file: .document(path: id, page: nil)
        case .chat: .chat(id: id)
        case .skill, .tool, .app: nil
        }
    }
}

extension ShownReference {
    /// It beside a message's text, as `label` names it now.
    init(_ kind: Reference.Kind, id: String, label: String, sort: String = "") {
        self.init(SentReference(Reference(kind: kind, id: id, label: label)), sort: sort)
    }

    var symbol: String { sent.reference.symbol(sort: sort) }

    /// Its page, while it is there.
    var destination: Destination? { isDeleted ? nil : sent.reference.destination }

    /// Its name, or what is left of one deleted before names were kept.
    var title: String {
        sent.reference.label.isEmpty ? String(localized: "Deleted") : sent.reference.label
    }

    /// Between a token id's kind, sort and own id.
    private static let separator: Character = "|"

    /// It in a sentence: the token's id says all of it, so one copied to another message still names it.
    var token: TextToken {
        let id = [sent.reference.kind.rawValue, sort, sent.reference.id].joined(separator: String(Self.separator))
        let note = isDeleted ? String(localized: "Deleted") : nil
        return TextToken(id: id, title: title, systemImage: symbol, note: note)
    }

    /// What `token` stands for; nil for one that isn't a reference's.
    init?(_ token: TextToken) {
        let parts = token.id.split(separator: Self.separator, maxSplits: 2, omittingEmptySubsequences: false)
        guard parts.count == 3, let kind = Reference.Kind(rawValue: String(parts[0])) else { return nil }
        self.init(kind, id: String(parts[2]), label: token.title, sort: String(parts[1]))
        isDeleted = token.note != nil
    }
}

extension ReferenceRow {
    /// It as a message shows it; a skill's description isn't what sort it is.
    var shown: ShownReference {
        ShownReference(SentReference(reference), sort: reference.kind == .skill ? "" : detail)
    }

    /// What it is, quietly beside its name.
    var note: String? {
        switch reference.kind {
        case .skill: detail
        case .entity: PeopleCopy.kind(detail)
        case .tool, .app, .meeting, .file, .chat: nil
        }
    }
}

extension ReferenceGroup {
    var title: String {
        switch self {
        case .recent: String(localized: "Recent")
        case .skills: SkillsCopy.title
        case .tools: String(localized: "Apps & Tools")
        case .meetings: String(localized: "Meetings")
        case .people: PeopleCopy.title
        case .files: String(localized: "Files")
        case .chats: String(localized: "Chats")
        }
    }

    var symbol: String {
        switch self {
        case .recent: "clock"
        case .skills: SkillsCopy.symbol
        case .tools: ToolCallTitle.mcpSymbol
        case .meetings: SessionSymbol.meeting
        case .people: PeopleCopy.symbol
        case .files: SessionSymbol.document
        case .chats: SessionSymbol.chat
        }
    }

    /// What it says with nothing in it.
    var emptyTitle: String {
        switch self {
        case .skills: String(localized: "No skills yet")
        case .meetings: String(localized: "No meetings yet")
        case .people: String(localized: "No people or projects yet")
        case .files: String(localized: "No files in Knowledge yet")
        case .chats: String(localized: "No other chats yet")
        case .recent, .tools: String(localized: "Nothing here yet")
        }
    }
}

extension ReferenceState {
    /// Why it isn't simply ready.
    var reason: String? {
        switch self {
        case .ready: nil
        case .offInTools: String(localized: "Off in Tools")
        case .needsImageModel: String(localized: "Choose an image model")
        case .memoryOff: String(localized: "Memory is off")
        case .notConnected: String(localized: "Not connected")
        case .modelTakesNoTools: String(localized: "This model can’t use tools")
        case .modelHasNoWebSearch: String(localized: "This model can’t search the web")
        }
    }

    /// The Settings pane that makes it ready, for one that only needs setting up.
    var pane: SettingsPane? {
        switch self {
        case .needsImageModel: .defaultModels
        case .memoryOff: .personalization
        case .notConnected: .mcp
        case .ready, .offInTools, .modelTakesNoTools, .modelHasNoWebSearch: nil
        }
    }

    /// Nothing the person can do makes it work with this chat's model.
    var isUnusable: Bool { self == .modelTakesNoTools || self == .modelHasNoWebSearch }
}
