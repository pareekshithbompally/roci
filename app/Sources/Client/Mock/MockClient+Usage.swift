import Foundation

extension UsageReport {
    /// A sample week for the demo backend (`--mock`, previews, screenshots): three models over the days so far.
    static func demo(now: Date = Date()) -> UsageReport {
        let calendar = Calendar.current
        let start = calendar.dateInterval(of: .weekOfYear, for: now)?.start ?? now
        let name = { (provider: String, title: String, model: String, label: String) in
            UsageModelName(
                key: provider + "/" + model, provider: provider, providerTitle: title, model: model, label: label)
        }
        let parts = [
            UsagePart(
                key: "openai/gpt-4.1-mini", model: name("openai", "OpenAI", "gpt-4.1-mini", "GPT-4.1 mini"),
                cost: 0.42, calls: 61, tokens: 182_000, value: 0.42, named: true),
            UsagePart(
                key: "anthropic/claude-sonnet-4-5",
                model: name("anthropic", "Anthropic", "claude-sonnet-4-5", "Claude Sonnet 4.5"), cost: 0.31,
                calls: 12, tokens: 41_000, value: 0.31, named: true),
            UsagePart(
                key: "on-device/parakeet", model: name("on-device", "On this device", "parakeet", "Parakeet"),
                cost: 0, calls: 9, tokens: 0, value: 0, named: true),
        ]
        let shares: [[Double]] = [[0.12, 0.05, 0], [0.08, 0.11, 0], [0.15, 0.04, 0], [0.07, 0.11, 0]]
        let buckets = (0..<7).map { day -> UsageReportBucket in
            let at = calendar.date(byAdding: .day, value: day, to: start) ?? start
            let named = day < shares.count ? shares[day] : [0, 0, 0]
            return UsageReportBucket(
                startAt: at, started: at <= now, cost: named.reduce(0, +), calls: day < shares.count ? 20 : 0,
                tokens: day < shares.count ? 55_000 : 0, value: named.reduce(0, +), named: named, other: 0)
        }
        return UsageReport(
            measure: .cost, bucketSize: .day, sinceAt: start, untilAt: start.addingTimeInterval(7 * 86_400),
            buckets: buckets, parts: parts, total: 0.73, average: 0.18, change: 0.12, totalCost: 0.73, totalCalls: 82,
            unpricedCalls: 3, callsAverage: 20, busiest: 2, inputTokens: 200_000, outputTokens: 23_000,
            cachedShare: 0.31, tokensAverage: 55_750, tools: 4, unpricedModels: 1, neverUsed: false)
    }
}
