import Bindings
import Foundation

extension ListedModel {
    init(_ value: Bindings.ListedModel) {
        self.init(
            id: value.id,
            report: ModelReport(value.report),
            loaded: value.loaded
        )
    }
}
