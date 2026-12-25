import Bindings
import Client
import Foundation

extension SelfQuestion {
    init(_ value: Bindings.SelfQuestion) {
        self.init(guess: value.guess.map(Entity.init))
    }
}
