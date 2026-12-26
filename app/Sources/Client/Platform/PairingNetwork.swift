/// How this computer is found by the devices paired with it.
public protocol PairingNetwork: Sendable {
    /// The name its user gave it.
    func computerName() -> String
    /// Its host names and addresses, the closest network first.
    func addresses() -> [String]
}
