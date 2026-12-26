/// Where a computer can be reached.
public struct ComputerReach: Sendable, Hashable {
    /// The closest network first.
    public var addresses: [String]
    /// One of them works from any network.
    public var worksAway: Bool

    public init(addresses: [String], worksAway: Bool) {
        self.addresses = addresses
        self.worksAway = worksAway
    }
}
