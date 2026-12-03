public enum FactSource: String, Sendable, Hashable, CaseIterable {
    case user
    case provider
    case catalog
    case similarName
    case nameRule
    case `default`
}
