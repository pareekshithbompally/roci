import Bindings
import Foundation

extension ModelChoice {
    init(_ value: Bindings.ModelChoice) {
        self.init(
            value: value.value,
            provider: value.provider,
            modelId: value.modelId,
            label: value.label,
            ready: value.ready,
            hint: value.hint,
            profile: value.profile.map { ModelProfile($0) }
        )
    }
}
