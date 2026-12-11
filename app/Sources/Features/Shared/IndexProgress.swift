/// How far each source's passages have come while the index reads it, by its key; gone once it is done.
public struct IndexProgress: Sendable, Equatable {
    private var fractions: [String: Double] = [:]

    public init() {}

    /// The share read so far; nil before the first batch, or once done.
    public func fraction(of key: String) -> Double? { fractions[key] }

    public mutating func update(_ key: String, done: Int, total: Int) {
        guard total > 0 else { return }
        fractions[key] = Double(done) / Double(total)
    }

    public mutating func finish(_ key: String) {
        fractions[key] = nil
    }
}
