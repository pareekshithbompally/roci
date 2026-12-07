import Bindings
import Foundation

extension AppleNote {
    init(_ value: Bindings.AppleNote) {
        self.init(
            folder: value.folder, tag: value.tag, title: value.title, createdAt: Date(unixMs: value.createdAt),
            headHtml: value.headHtml, bodyHtml: value.bodyHtml)
    }
}
