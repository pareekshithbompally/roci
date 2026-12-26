/// How a paired device stands with its computer.
public enum ConnectionState: Sendable, Hashable, CaseIterable {
    case connecting
    case connected
    /// It doesn't answer; the device keeps trying.
    case unreachable
    /// The computer removed this device: pair again.
    case unpaired
    /// This app must be updated to work with the computer's.
    case deviceOutdated
    /// The computer's app must be updated.
    case computerOutdated
}
