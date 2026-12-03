import Bindings
import Foundation

extension DictationPage {
    init(_ value: Bindings.DictationsListResult) {
        self.init(
            items: value.items.map(Dictation.init),
            total: Int(value.total)
        )
    }
}
