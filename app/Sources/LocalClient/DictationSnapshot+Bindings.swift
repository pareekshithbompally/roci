import Bindings
import Client
import Foundation

extension DictationSnapshot {
    init(_ value: Bindings.DictationSnapshot) {
        self.init(id: value.id, state: DictationState(value.state), changedAt: Date(unixMs: value.changedAt))
    }
}
