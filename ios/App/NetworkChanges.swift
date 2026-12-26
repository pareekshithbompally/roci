import Features
import Network

/// Says which network the iPhone is on, now and each time it changes, so the connection is checked at once.
@MainActor
final class NetworkChanges {
    private let monitor = NWPathMonitor()

    func onChange(_ act: @escaping @MainActor (NetworkAccess) -> Void) {
        monitor.pathUpdateHandler = { path in
            let access = Self.readAccess(of: path)
            Task { @MainActor in act(access) }
        }
        monitor.start(queue: .main)
    }

    private nonisolated static func readAccess(of path: NWPath) -> NetworkAccess {
        guard path.status == .satisfied else { return .none }
        let isLocal = path.usesInterfaceType(.wifi) || path.usesInterfaceType(.wiredEthernet)
        return path.usesInterfaceType(.cellular) && !isLocal ? .cellular : .local
    }

    deinit { monitor.cancel() }
}
