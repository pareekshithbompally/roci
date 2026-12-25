import Bindings
import Client
import Foundation

extension ToolUsage {
    init(_ value: Bindings.ToolBreakdown) {
        self.init(
            tool: value.tool,
            calls: Int(value.calls),
            failed: Int(value.failed),
            avgMs: value.avgMs,
            lastUsedAt: Date(unixMs: value.lastUsedAt)
        )
    }
}
