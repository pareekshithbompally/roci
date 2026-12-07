import Foundation

public struct ToolUsage: Sendable, Hashable, Identifiable {
    public var id: String { tool }
    public var tool: String
    public var calls: Int
    public var failed: Int
    public var avgMs: Double?
    public var lastUsedAt: Date

    public init(
        tool: String,
        calls: Int,
        failed: Int,
        avgMs: Double? = nil,
        lastUsedAt: Date
    ) {
        self.tool = tool
        self.calls = calls
        self.failed = failed
        self.avgMs = avgMs
        self.lastUsedAt = lastUsedAt
    }
}
