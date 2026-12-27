/// The line to the paired computer, as the iPhone's screens follow it.
public protocol ComputerLink: Sendable {
    /// How it stands: now, then each change.
    func connectionStates() -> AsyncStream<ConnectionState>
    /// Checks the connection, or tries again now.
    func wake()
    /// The connection there is goes through Tailscale.
    func isConnectedAway() -> Bool
    /// Really reaches the computer through Tailscale, beside the connection there is.
    func checkAway() async -> Bool
}
