/// A platform service's failure: `unavailable` turns the feature off, `failed` is reported.
public enum PlatformFailure: Error, Sendable, Hashable {
    case unavailable(String)
    case failed(String)
}
