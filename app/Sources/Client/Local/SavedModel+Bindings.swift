import Bindings
import Foundation

extension SavedModel {
    init(_ value: Bindings.SavedModel) {
        self.init(
            id: value.id,
            name: value.name,
            displayName: value.displayName,
            reported: value.reported.map { ModelReport($0) },
            overrides: value.overrides.map { ModelOverrides($0) },
            price: value.price.map { SavedPrice($0) },
            rest: value.rest
        )
    }
}
