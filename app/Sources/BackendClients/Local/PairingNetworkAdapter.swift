#if os(macOS)
    import Bindings
    import Client

    /// `PairingNetwork` as the backend's `PairingNetwork` callback (ADR 0020).
    final class PairingNetworkAdapter: Bindings.PairingNetwork {
        private let network: any PairingNetwork

        init(_ network: any PairingNetwork) {
            self.network = network
        }

        func computerName() -> String { network.computerName() }

        func readReach() -> Bindings.ComputerReach { network.reach().bindings }
    }
#endif
