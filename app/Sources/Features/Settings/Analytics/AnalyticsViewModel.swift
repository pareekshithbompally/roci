import Client
import Foundation
import Observation

/// Settings › Analytics: what AI requests used and cost. Rust shapes every figure (windows, averages, the lead
/// measure, the five named parts and Other, the change, prices and their sources); this picks the period, steps
/// through it, and opens the pages.
@Observable @MainActor
public final class AnalyticsViewModel {
    /// The pages Analytics drills into.
    public enum Route: Hashable, Sendable {
        case part(key: String)
        case tools
        case prices
    }

    public private(set) var period: UsagePeriod = .week
    /// How many periods back (0 is the current one).
    public private(set) var offset = 0
    public private(set) var split: UsageSplit = .model
    public private(set) var report = UsageReport()
    /// The bar picked in the lead chart, by its start.
    public var picked: Date?
    public private(set) var tools: [ToolUsage] = []
    public private(set) var prices: [PriceRow] = []
    public private(set) var part: UsagePartPage?
    public let saving = SaveTracker()

    private let client: any BackendClient

    public init(client: any BackendClient) {
        self.client = client
    }

    public func load() async {
        await saving.load { report = try await client.getUsageReport(period: period, offset: offset, split: split) }
    }

    /// Loads the report for the current choice; a load overtaken by a newer choice is dropped, so quick clicks never
    /// land an older period's report under the newer title.
    private func reload() async {
        picked = nil
        loads += 1
        let load = loads
        let (period, offset, split) = (period, offset, split)
        var fresh: UsageReport?
        await saving.run { fresh = try await client.getUsageReport(period: period, offset: offset, split: split) }
        if load == loads, let fresh { report = fresh }
    }

    /// Loads started, so only the latest lands.
    private var loads = 0

    public func setPeriod(_ period: UsagePeriod) async {
        self.period = period
        offset = 0
        await reload()
    }

    /// Steps to the period before (`back`) or after; never past the current one.
    public func step(back: Bool) async {
        offset = max(0, offset + (back ? 1 : -1))
        await reload()
    }

    public var canStepForward: Bool { offset > 0 }

    public func setSplit(_ split: UsageSplit) async {
        self.split = split
        await reload()
    }

    /// The bucket the picked bar is in.
    public var pickedBucket: UsageReportBucket? {
        guard let picked else { return nil }
        let unit: Calendar.Component = report.bucketSize == .month ? .month : .day
        return report.buckets.first { Calendar.current.isDate($0.startAt, equalTo: picked, toGranularity: unit) }
    }

    /// The five named parts, in the chart's order.
    public var namedParts: [UsagePart] { report.parts.filter(\.named) }

    // MARK: Pages

    public func loadPart(_ key: String) async {
        part = nil
        await saving.run {
            part = try await client.getUsagePart(period: period, offset: offset, split: split, key: key)
        }
    }

    public func loadTools() async {
        await saving.run { tools = try await client.listUsageTools(period: period, offset: offset) }
    }

    public func loadPrices() async {
        await saving.run { prices = try await client.listModelPrices() }
    }

    /// Saves a model's price (all nil clears it: the catalog's applies again); Rust prices its earlier calls.
    @discardableResult
    public func setPrice(_ row: PriceRow, input: Double?, output: Double?, perMinute: Double?) async -> Bool {
        let saved = await saving.run {
            try await client.updateProviders(
                .setModelPrice(
                    provider: row.name.provider, model: row.name.model, inputPer1m: input, outputPer1m: output,
                    perMinute: perMinute))
        }
        await loadPrices()
        await reload()
        return saved
    }
}
