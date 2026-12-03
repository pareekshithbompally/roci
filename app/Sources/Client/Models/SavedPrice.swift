import Foundation

public struct SavedPrice: Sendable, Hashable {
    public var inputPer1m: Double
    public var outputPer1m: Double
    public var perMinute: Double?

    public init(
        inputPer1m: Double,
        outputPer1m: Double,
        perMinute: Double? = nil
    ) {
        self.inputPer1m = inputPer1m
        self.outputPer1m = outputPer1m
        self.perMinute = perMinute
    }
}
