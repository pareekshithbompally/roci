import Foundation
import Network

/// Watches the network path and calls `onRestored` when a connection comes back after being down (the backend then
/// reconnects its remote MCP servers).
final class NetworkMonitor: Sendable {
    private let monitor = NWPathMonitor()

    init(onRestored: @escaping @Sendable () -> Void) {
        let wasDown = WasDown()
        monitor.pathUpdateHandler = { path in
            let down = path.status != .satisfied
            if wasDown.swap(down), !down { onRestored() }
        }
        monitor.start(queue: DispatchQueue(label: "network"))
    }

    deinit {
        monitor.cancel()
    }
}

/// The last path state, read and replaced on the monitor's queue.
private final class WasDown: @unchecked Sendable {
    private var value = false

    /// Stores `down` and returns the state before.
    func swap(_ down: Bool) -> Bool {
        defer { value = down }
        return value
    }
}
