import Foundation

public struct UsageQuery: Sendable, Hashable {
    public var sinceAt: Date?
    public var untilAt: Date?
    public var bucket: UsageBucketSize?

    public init(
        sinceAt: Date? = nil,
        untilAt: Date? = nil,
        bucket: UsageBucketSize? = nil
    ) {
        self.sinceAt = sinceAt
        self.untilAt = untilAt
        self.bucket = bucket
    }
}
