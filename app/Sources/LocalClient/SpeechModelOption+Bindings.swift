import Bindings
import Client
import Foundation

extension SpeechModelOption {
    init(_ value: Bindings.SpeechModelOption) {
        self.init(
            provider: value.provider,
            providerTitle: value.providerTitle,
            model: value.model,
            label: value.label,
            ready: value.ready,
            live: value.live,
            step: value.step.map(SetupStep.init),
            maker: value.maker,
            logo: value.logo,
            capabilities: ShownCapabilities(value.capabilities),
            terms: TermsUse(value.terms),
            sendsAudio: value.sendsAudio
        )
    }
}
