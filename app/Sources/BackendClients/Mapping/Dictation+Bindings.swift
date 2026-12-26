import Bindings
import Client
import Foundation

extension Dictation {
    init(_ value: Bindings.DictationRow) {
        self.init(
            id: value.id,
            text: value.text,
            createdAt: Date(unixMs: value.createdAt),
            durationMs: value.durationMs.map { Int($0) },
            model: value.model.map(ModelCredit.init)
        )
    }
}
