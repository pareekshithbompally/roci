import Bindings
import Foundation

extension Dictation {
    init(_ value: Bindings.DictationRow) {
        self.init(
            id: value.id,
            text: value.text,
            createdAt: Date(unixMs: value.createdAt),
            durationMs: value.durationMs.map { Int($0) },
            model: value.model
        )
    }

    var bindings: Bindings.DictationRow {
        Bindings.DictationRow(
            id: id,
            text: text,
            createdAt: createdAt.unixMs,
            durationMs: durationMs.map { Int64($0) },
            model: model
        )
    }
}
