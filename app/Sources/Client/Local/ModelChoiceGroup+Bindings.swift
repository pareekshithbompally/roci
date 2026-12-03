import Bindings
import Foundation

extension ModelChoiceGroup {
    init(_ value: Bindings.ModelChoiceGroup) {
        self.init(
            provider: value.provider,
            choices: value.choices.map(ModelChoice.init)
        )
    }
}
