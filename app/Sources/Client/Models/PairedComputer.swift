/// The computer a device is paired with.
public struct PairedComputer: Sendable, Hashable, Codable {
    public var name: String
    /// Its public key as text: the one the device trusts.
    public var key: String
    /// Where it can be reached, the closest network first.
    public var addresses: [String]

    public init(name: String, key: String, addresses: [String]) {
        self.name = name
        self.key = key
        self.addresses = addresses
    }
}
