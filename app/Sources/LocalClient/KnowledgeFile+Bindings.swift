import Bindings
import Client
import Foundation

extension KnowledgeFile {
    init(_ value: Bindings.KnowledgeFile) {
        self.init(
            id: value.id,
            path: value.path,
            name: value.name,
            mediaType: value.mediaType,
            isNote: value.isNote,
            isText: value.isText,
            pages: value.pages.map(Int.init),
            addedAt: Date(unixMs: value.addedAt),
            state: value.state.map(SourceState.init),
            error: value.error,
            pictures: value.pictures,
            picturesTotal: Int(value.picturesTotal),
            picturesDone: Int(value.picturesDone)
        )
    }
}
