import Bindings
import Foundation

extension DocumentHit {
    init(_ value: Bindings.FileHit) {
        self.init(
            path: value.path,
            name: value.name,
            chunkText: value.chunkText,
            page: value.page.map { Int($0) },
            score: value.score
        )
    }
}
