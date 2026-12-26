import Bindings
import Client
import Foundation

extension ModelChoice {
    init(_ value: Bindings.ModelChoice) {
        self.init(
            value: value.value,
            provider: value.provider,
            modelId: value.modelId,
            label: value.label,
            ready: value.ready,
            step: value.step.map(SetupStep.init),
            maker: value.maker,
            logo: value.logo,
            profile: value.profile.map { ModelProfile($0) },
            capabilities: ShownCapabilities(value.capabilities)
        )
    }
}
