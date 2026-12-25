import Bindings
import Client
import Foundation

extension MemoryInput {
    init(_ value: Bindings.MemoryInput) {
        self.init(
            id: value.id,
            text: value.text,
            source: value.source,
            about: value.about.map { EntityRef($0) },
            pinned: value.pinned
        )
    }

    var bindings: Bindings.MemoryInput {
        Bindings.MemoryInput(
            id: id,
            text: text,
            source: source,
            about: about.map { $0.bindings },
            pinned: pinned
        )
    }
}
