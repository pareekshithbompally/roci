import Bindings
import Client
import Foundation

extension DictationPage {
    init(_ value: Bindings.DictationPage) {
        self.init(
            items: value.items.map(Dictation.init),
            next: value.next
        )
    }
}
