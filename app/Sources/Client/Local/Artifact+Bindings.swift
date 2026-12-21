import Bindings
import Foundation

extension Artifact {
    init(_ value: Bindings.Artifact) {
        self.init(
            id: value.id, path: value.path, chatId: value.chatId, title: value.title, tags: value.tags,
            version: Int(value.version), createdAt: Date(unixMs: value.createdAt))
    }
}
