import Bindings
import Client

extension Reference {
    init(_ v: Bindings.Reference) { self.init(kind: Kind(v.kind), id: v.id, label: v.label) }

    var bindings: Bindings.Reference { .init(kind: kind.bindings, id: id, label: label) }
}

extension Reference.Kind {
    init(_ v: Bindings.ReferenceKind) {
        self =
            switch v {
            case .skill: .skill
            case .tool: .tool
            case .app: .app
            case .meeting: .meeting
            case .entity: .entity
            case .file: .file
            case .chat: .chat
            }
    }

    var bindings: Bindings.ReferenceKind {
        switch self {
        case .skill: .skill
        case .tool: .tool
        case .app: .app
        case .meeting: .meeting
        case .entity: .entity
        case .file: .file
        case .chat: .chat
        }
    }
}

extension SentReference {
    init(_ v: Bindings.SentReference) {
        self.init(Reference(v.reference), range: v.range.map(TextRange.init), sendWhole: v.sendWhole)
    }

    var bindings: Bindings.SentReference {
        .init(reference: reference.bindings, range: range?.bindings, sendWhole: sendWhole)
    }
}

extension ShownReference {
    init(_ v: Bindings.ShownReference) {
        self.init(SentReference(v.sent), sort: v.sort, isDeleted: v.isDeleted)
    }
}
