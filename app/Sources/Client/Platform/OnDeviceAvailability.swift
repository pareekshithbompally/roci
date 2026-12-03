public enum OnDeviceAvailability: Sendable, Hashable {
    case available
    case deviceNotEligible
    case appleIntelligenceOff
    case modelNotReady
    case unsupportedSystem
    case unknown
}
