import Bindings
import Foundation

extension UsagePeriod {
    var bindings: Bindings.UsagePeriod {
        switch self {
        case .week: .week
        case .month: .month
        case .all: .all
        }
    }
}

extension UsageSplit {
    var bindings: Bindings.UsageSplit {
        switch self {
        case .model: .model
        case .useCase: .useCase
        }
    }
}

extension UsageMeasure {
    init(_ value: Bindings.UsageMeasure) {
        switch value {
        case .cost: self = .cost
        case .requests: self = .requests
        }
    }
}

extension UsageModelName {
    init(_ value: Bindings.UsageModelName) {
        self.init(
            key: value.key, provider: value.provider, providerTitle: value.providerTitle, model: value.model,
            label: value.label)
    }
}

extension UsagePart {
    init(_ value: Bindings.UsagePart) {
        self.init(
            key: value.key, model: value.model.map(UsageModelName.init), cost: value.cost, calls: Int(value.calls),
            tokens: Int(value.tokens), value: value.value, named: value.named)
    }
}

extension UsageReport {
    init(_ value: Bindings.UsageReport) {
        self.init(
            measure: UsageMeasure(value.measure), bucketSize: UsageBucketSize(value.bucketSize),
            sinceAt: value.sinceAt.map { Date(unixMs: $0) }, untilAt: Date(unixMs: value.untilAt),
            buckets: value.buckets.map { bucket in
                UsageReportBucket(
                    startAt: Date(unixMs: bucket.startAt), started: bucket.started, cost: bucket.cost,
                    calls: Int(bucket.calls), tokens: Int(bucket.tokens), value: bucket.value, named: bucket.named,
                    other: bucket.other)
            },
            parts: value.parts.map(UsagePart.init), total: value.total, average: value.average, change: value.change,
            totalCost: value.totalCost, totalCalls: Int(value.totalCalls), unpricedCalls: Int(value.unpricedCalls),
            callsAverage: value.callsAverage, busiest: value.busiest.map(Int.init), inputTokens: Int(value.inputTokens),
            outputTokens: Int(value.outputTokens), cachedShare: value.cachedShare, tokensAverage: value.tokensAverage,
            tools: Int(value.tools), unpricedModels: Int(value.unpricedModels), neverUsed: value.neverUsed)
    }
}

extension UsagePartPage {
    init(_ value: Bindings.UsagePartPage) {
        self.init(
            measure: UsageMeasure(value.measure), bucketSize: UsageBucketSize(value.bucketSize),
            buckets: value.buckets.map {
                UsagePartBucket(startAt: Date(unixMs: $0.startAt), started: $0.started, value: $0.value)
            },
            total: value.total, average: value.average, pairs: value.pairs.map(UsagePart.init),
            calls: Int(value.calls), inputTokens: Int(value.inputTokens), outputTokens: Int(value.outputTokens),
            audioSeconds: value.audioSeconds, cost: value.cost, unpricedCalls: Int(value.unpricedCalls),
            costPerRequest: value.costPerRequest, price: value.price.map(PriceRow.init))
    }
}

extension PriceRow {
    init(_ value: Bindings.PriceRow) {
        let source: PriceSource =
            switch value.source {
            case .free: .free
            case .yours: .yours
            case .catalog: .catalog
            case .none: .none
            }
        self.init(
            name: UsageModelName(value.name), source: source, yours: value.yours.map(ModelPrice.init),
            catalog: value.catalog.map(ModelPrice.init), editable: value.editable)
    }
}

extension PriceProblem {
    /// Why a price's fields can't be saved, as Rust checks them; nil when they can (all empty clears the price).
    public static func check(inputPer1m: Double?, outputPer1m: Double?, perMinute: Double?) -> PriceProblem? {
        Bindings.checkModelPrice(inputPer1m: inputPer1m, outputPer1m: outputPer1m, perMinute: perMinute).map {
            switch $0 {
            case .negativeRate: .negativeRate
            case .ratesApart: .ratesApart
            }
        }
    }
}
