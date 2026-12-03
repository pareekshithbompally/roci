public enum OnDeviceModelError: Error, Sendable, Hashable {
    case contextWindow(String?)
    case refused(String?)
    case unavailable(String?)
    case timeout(String?)
    case failed(String?)
}
