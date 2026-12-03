import Bindings
import Foundation

extension ProviderInput {
    init(_ value: Bindings.ProviderUpsertInput) {
        self.init(
            provider: value.provider,
            active: value.active,
            apiKey: value.apiKey,
            baseUrl: value.baseUrl,
            data: value.data
        )
    }

    var bindings: Bindings.ProviderUpsertInput {
        Bindings.ProviderUpsertInput(
            provider: provider,
            active: active,
            apiKey: apiKey,
            baseUrl: baseUrl,
            data: data
        )
    }
}
