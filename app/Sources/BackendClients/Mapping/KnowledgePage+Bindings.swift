import Bindings
import Client

extension KnowledgeShow {
    var bindings: Bindings.KnowledgeShow {
        switch self {
        case .all: .all
        case .documents: .documents
        case .notes: .notes
        }
    }
}

extension KnowledgePage {
    init(_ value: Bindings.KnowledgePage) {
        self.init(
            hits: value.hits.map {
                KnowledgeHit(file: KnowledgeFile($0.file), nameRanges: $0.nameRanges.map(TextRange.init))
            },
            next: value.next)
    }
}
