import Bindings
import Client
import Foundation

extension Artifact {
    init(_ value: Bindings.Artifact) {
        self.init(
            id: value.id, path: value.path, chatId: value.chatId, title: value.title, tags: value.tags,
            version: Int(value.version), createdAt: Date(unixMs: value.createdAt))
    }
}

extension ArtifactDetail {
    init(_ value: Bindings.ArtifactPage) {
        self.init(
            artifact: Artifact(value.artifact), content: value.content, shown: value.shown,
            versions: value.versions.map {
                ArtifactVersion(version: Int($0.version), createdAt: Date(unixMs: $0.createdAt))
            })
    }
}
