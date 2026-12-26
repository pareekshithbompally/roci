import Bindings
import Client
import Foundation

extension LiveText {
    init(_ value: Bindings.LiveText) {
        self.init(
            committed: value.committed,
            tentative: value.tentative
        )
    }

    var bindings: Bindings.LiveText {
        Bindings.LiveText(
            committed: committed,
            tentative: tentative
        )
    }
}
