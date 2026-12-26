#if os(iOS)
    import Bindings
    import Client

    extension ConnectionState {
        init(_ value: Bindings.RemoteState) {
            self =
                switch value {
                case .connecting: .connecting
                case .connected: .connected
                case .unreachable: .unreachable
                case .unpaired: .unpaired
                case .deviceOutdated: .deviceOutdated
                case .computerOutdated: .computerOutdated
                }
        }
    }
#endif
