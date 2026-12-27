import Bindings
import Client
import Foundation

extension ModelChoiceGroup {
    init(_ value: Bindings.ModelChoiceGroup) {
        self.init(
            provider: value.provider,
            title: value.title,
            kind: value.kind.map { ProviderKind($0) },
            choices: value.choices.map(ModelChoice.init),
            needsSetup: value.needsSetup.map(ModelChoice.init)
        )
    }
}
