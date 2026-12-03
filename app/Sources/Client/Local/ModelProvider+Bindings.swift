import Bindings
import Foundation

extension ModelProvider {
    init(_ value: Bindings.ModelProvider) {
        self.init(
            provider: value.provider,
            active: value.active,
            apiKey: value.apiKey,
            baseUrl: value.baseUrl,
            settings: value.settings,
            models: value.models.map(SavedModel.init),
            serverApp: value.serverApp
        )
    }
}
