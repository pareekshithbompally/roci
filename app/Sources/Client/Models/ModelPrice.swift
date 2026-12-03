import Foundation

public struct ModelPrice: Sendable, Hashable {
    public var inputPer1m: Double
    public var outputPer1m: Double
    public var perMinute: Double?
    public var cacheReadPer1m: Double?
    public var cacheWritePer1m: Double?

    public init(
        inputPer1m: Double,
        outputPer1m: Double,
        perMinute: Double? = nil,
        cacheReadPer1m: Double? = nil,
        cacheWritePer1m: Double? = nil
    ) {
        self.inputPer1m = inputPer1m
        self.outputPer1m = outputPer1m
        self.perMinute = perMinute
        self.cacheReadPer1m = cacheReadPer1m
        self.cacheWritePer1m = cacheWritePer1m
    }
}
