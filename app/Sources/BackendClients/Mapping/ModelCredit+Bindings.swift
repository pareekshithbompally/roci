import Bindings
import Client
import Foundation

extension ModelCredit {
    init(_ value: Bindings.ModelCredit) {
        self.init(
            provider: value.provider, providerTitle: value.providerTitle, model: value.model, label: value.label,
            logo: value.logo, maker: value.maker)
    }
}
