import Bindings
import Client
import Foundation

extension ModelUseCase {
    init(_ value: Bindings.ModelUseCase) {
        self.init(
            provider: value.provider,
            model: value.model,
            category: value.category,
            calls: Int(value.calls),
            tokens: Int(value.tokens),
            estimatedCost: value.estimatedCost
        )
    }
}
