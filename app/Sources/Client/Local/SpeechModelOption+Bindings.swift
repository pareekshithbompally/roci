import Bindings
import Foundation

extension SpeechModelOption {
    init(_ value: Bindings.SpeechModelOption) {
        self.init(
            provider: value.provider,
            model: value.model,
            label: value.label,
            ready: value.ready,
            live: value.live,
            hint: value.hint
        )
    }
}
