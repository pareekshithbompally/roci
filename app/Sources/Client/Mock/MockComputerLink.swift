/// A line that always stands as it is told to.
public struct MockComputerLink: ComputerLink {
    private let state: ConnectionState
    private let isAway: Bool
    private let worksAway: Bool

    /// `isAway`: connected through Tailscale; `worksAway`: what trying that finds.
    public init(_ state: ConnectionState = .connected, isAway: Bool = false, worksAway: Bool = false) {
        self.state = state
        self.isAway = isAway
        self.worksAway = worksAway
    }

    public func connectionStates() -> AsyncStream<ConnectionState> { AsyncStream { $0.yield(state) } }
    public func wake() {}
    public func isConnectedAway() -> Bool { isAway }
    public func checkAway() async -> Bool { worksAway }
}
