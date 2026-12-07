import Foundation

/// Which stretch of time Settings › Analytics covers.
public enum UsagePeriod: Sendable, Hashable, CaseIterable {
    case week, month, all
}

/// What the report's parts are.
public enum UsageSplit: Sendable, Hashable {
    case model, useCase
}

/// What the report leads with (Rust decides): cost when anything was priced, else requests.
public enum UsageMeasure: Sendable, Hashable {
    case cost, requests
}

/// A model's provider and name, as the app shows them.
public struct UsageModelName: Sendable, Hashable {
    /// `provider/model`: the model's id in the report and in Prices.
    public var key: String
    public var provider: String
    public var providerTitle: String
    public var model: String
    public var label: String

    public init(key: String, provider: String, providerTitle: String, model: String, label: String) {
        self.key = key
        self.provider = provider
        self.providerTitle = providerTitle
        self.model = model
        self.label = label
    }
}

/// One model or use case in the report.
public struct UsagePart: Sendable, Hashable, Identifiable {
    /// `provider/model`, or the use case.
    public var key: String
    /// nil for a use case.
    public var model: UsageModelName?
    public var cost: Double
    public var calls: Int
    public var tokens: Int
    /// Its lead measure (cost or requests), as Rust measures it.
    public var value: Double
    /// Among the five named (coloured) parts; the rest add up to Other.
    public var named: Bool
    public var id: String { key }

    public init(
        key: String, model: UsageModelName?, cost: Double, calls: Int, tokens: Int, value: Double, named: Bool
    ) {
        self.key = key
        self.model = model
        self.cost = cost
        self.calls = calls
        self.tokens = tokens
        self.value = value
        self.named = named
    }
}

/// One bucket: a local day, or a month for all time.
public struct UsageReportBucket: Sendable, Hashable, Identifiable {
    public var startAt: Date
    public var started: Bool
    public var cost: Double
    public var calls: Int
    public var tokens: Int
    /// The bucket's lead measure.
    public var value: Double
    /// The lead measure of each named part, in the parts' order.
    public var named: [Double]
    public var other: Double
    public var id: Date { startAt }

    public init(
        startAt: Date, started: Bool, cost: Double, calls: Int, tokens: Int, value: Double, named: [Double],
        other: Double
    ) {
        self.startAt = startAt
        self.started = started
        self.cost = cost
        self.calls = calls
        self.tokens = tokens
        self.value = value
        self.named = named
        self.other = other
    }
}

/// Settings › Analytics: one period's usage, shaped by Rust.
public struct UsageReport: Sendable, Hashable {
    public var measure: UsageMeasure
    public var bucketSize: UsageBucketSize
    public var sinceAt: Date?
    public var untilAt: Date
    public var buckets: [UsageReportBucket]
    public var parts: [UsagePart]
    public var total: Double
    public var average: Double
    /// A fraction; nil for all time or when the period before had none.
    public var change: Double?
    public var totalCost: Double
    public var totalCalls: Int
    public var unpricedCalls: Int
    public var callsAverage: Double
    public var busiest: Int?
    public var inputTokens: Int
    public var outputTokens: Int
    public var cachedShare: Double
    public var tokensAverage: Double
    public var tools: Int
    public var unpricedModels: Int
    public var neverUsed: Bool

    public init(
        measure: UsageMeasure = .requests, bucketSize: UsageBucketSize = .day, sinceAt: Date? = nil,
        untilAt: Date = .now, buckets: [UsageReportBucket] = [], parts: [UsagePart] = [], total: Double = 0,
        average: Double = 0, change: Double? = nil, totalCost: Double = 0, totalCalls: Int = 0,
        unpricedCalls: Int = 0, callsAverage: Double = 0, busiest: Int? = nil, inputTokens: Int = 0,
        outputTokens: Int = 0, cachedShare: Double = 0, tokensAverage: Double = 0, tools: Int = 0,
        unpricedModels: Int = 0, neverUsed: Bool = true
    ) {
        self.measure = measure
        self.bucketSize = bucketSize
        self.sinceAt = sinceAt
        self.untilAt = untilAt
        self.buckets = buckets
        self.parts = parts
        self.total = total
        self.average = average
        self.change = change
        self.totalCost = totalCost
        self.totalCalls = totalCalls
        self.unpricedCalls = unpricedCalls
        self.callsAverage = callsAverage
        self.busiest = busiest
        self.inputTokens = inputTokens
        self.outputTokens = outputTokens
        self.cachedShare = cachedShare
        self.tokensAverage = tokensAverage
        self.tools = tools
        self.unpricedModels = unpricedModels
        self.neverUsed = neverUsed
    }
}

/// One bucket of a part page.
public struct UsagePartBucket: Sendable, Hashable, Identifiable {
    public var startAt: Date
    public var started: Bool
    public var value: Double
    public var id: Date { startAt }

    public init(startAt: Date, started: Bool, value: Double) {
        self.startAt = startAt
        self.started = started
        self.value = value
    }
}

/// Settings › Analytics › a model or use case in the period.
public struct UsagePartPage: Sendable, Hashable {
    public var measure: UsageMeasure
    public var bucketSize: UsageBucketSize
    public var buckets: [UsagePartBucket]
    public var total: Double
    public var average: Double
    /// Its use cases (a model) or its models (a use case), largest first.
    public var pairs: [UsagePart]
    public var calls: Int
    public var inputTokens: Int
    public var outputTokens: Int
    public var audioSeconds: Double
    public var cost: Double
    public var unpricedCalls: Int
    /// The cost of a priced call; nil when no call was priced.
    public var costPerRequest: Double?
    /// A model's price row; nil for a use case.
    public var price: PriceRow?

    public init(
        measure: UsageMeasure, bucketSize: UsageBucketSize, buckets: [UsagePartBucket], total: Double,
        average: Double, pairs: [UsagePart], calls: Int, inputTokens: Int, outputTokens: Int, audioSeconds: Double,
        cost: Double, unpricedCalls: Int, costPerRequest: Double?, price: PriceRow?
    ) {
        self.costPerRequest = costPerRequest
        self.measure = measure
        self.bucketSize = bucketSize
        self.buckets = buckets
        self.total = total
        self.average = average
        self.pairs = pairs
        self.calls = calls
        self.inputTokens = inputTokens
        self.outputTokens = outputTokens
        self.audioSeconds = audioSeconds
        self.cost = cost
        self.unpricedCalls = unpricedCalls
        self.price = price
    }
}

/// Where a model's price comes from, in the order that decides it.
public enum PriceSource: Sendable, Hashable {
    case free, yours, catalog, none
}

/// One model in Settings › Analytics › Prices.
public struct PriceRow: Sendable, Hashable, Identifiable {
    public var name: UsageModelName
    public var source: PriceSource
    public var yours: ModelPrice?
    public var catalog: ModelPrice?
    /// Still saved on its provider, and not free: a price can be set.
    public var editable: Bool
    public var id: String { name.key }

    public init(name: UsageModelName, source: PriceSource, yours: ModelPrice?, catalog: ModelPrice?, editable: Bool) {
        self.name = name
        self.source = source
        self.yours = yours
        self.catalog = catalog
        self.editable = editable
    }
}

/// Why a model price's fields can't be saved (Rust checks them).
public enum PriceProblem: Sendable, Hashable {
    /// A rate is negative or not a number.
    case negativeRate
    /// Only one of the input and output rates was given.
    case ratesApart
}
