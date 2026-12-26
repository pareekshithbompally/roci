import Network

/// Says when the network changed, so the connection is checked at once.
@MainActor
final class NetworkChanges {
    private let monitor = NWPathMonitor()

    func onChange(_ act: @escaping @MainActor () -> Void) {
        monitor.pathUpdateHandler = { path in
            guard path.status == .satisfied else { return }
            Task { @MainActor in act() }
        }
        monitor.start(queue: .main)
    }

    deinit { monitor.cancel() }
}
