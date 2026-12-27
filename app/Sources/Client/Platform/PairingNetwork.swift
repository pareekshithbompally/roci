/// How this computer is found by the devices paired with it.
public protocol PairingNetwork: Sendable {
    /// The name its user gave it.
    func computerName() -> String
    /// Its host names and addresses now, without a port.
    func reach() -> ComputerReach
    /// `reach()` now, then again each time its networks change.
    func reaches() -> AsyncStream<ComputerReach>
}
