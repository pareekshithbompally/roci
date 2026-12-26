import Bindings
import Client

extension ComputerReach {
    init(_ value: Bindings.ComputerReach) {
        self.init(addresses: value.addresses, worksAway: value.worksAway)
    }

    var bindings: Bindings.ComputerReach { .init(addresses: addresses, worksAway: worksAway) }
}
