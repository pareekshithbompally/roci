import Bindings
import Foundation

extension Provider {
    init(_ value: Bindings.ProviderRow) {
        self.init(
            provider: value.provider,
            active: value.active,
            apiKey: value.apiKey,
            baseUrl: value.baseUrl,
            data: value.data,
            updatedAt: Date(unixMs: value.updatedAt)
        )
    }
}
