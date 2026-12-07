import Charts
import Client
import Foundation
import SwiftUI
import UI

/// The words and number formats of Settings › Analytics (Rust sends the figures).
enum AnalyticsWords {
    static func period(_ period: UsagePeriod) -> String {
        switch period {
        case .week: String(localized: "Week")
        case .month: String(localized: "Month")
        case .all: String(localized: "All Time")
        }
    }

    /// "This Week", "Last Month", or the period's dates further back.
    static func periodName(_ report: UsageReport, period: UsagePeriod, offset: Int) -> String {
        switch (period, offset) {
        case (.all, _): return String(localized: "All Time")
        case (.week, 0): return String(localized: "This Week")
        case (.week, 1): return String(localized: "Last Week")
        case (.month, 0): return String(localized: "This Month")
        case (.month, 1): return String(localized: "Last Month")
        case (.month, _):
            return (report.sinceAt ?? report.untilAt).formatted(.dateTime.month(.wide).year())
        case (.week, _):
            guard let since = report.sinceAt else { return "" }
            let last = Calendar.current.date(byAdding: .day, value: -1, to: report.untilAt) ?? report.untilAt
            return (since..<last).formatted(.interval.day().month(.abbreviated))
        }
    }

    /// A use case's name; one the app doesn't know shows as stored.
    static func useCase(_ key: String) -> String {
        switch key {
        case "chat": String(localized: "Chat")
        case "image": String(localized: "Images")
        case "summary": String(localized: "Summaries")
        case "transcription": String(localized: "Transcription")
        case "readAloud": String(localized: "Read aloud")
        default: key
        }
    }

    /// A part's name: a model's, or a use case's.
    static func part(_ part: UsagePart) -> String {
        part.model?.label ?? useCase(part.key)
    }

    /// A model's provider as its page and Prices show it.
    static func provider(_ name: UsageModelName) -> String { name.providerTitle }

    static func cost(_ value: Double) -> String {
        value > 0 && value < 0.01
            ? value.formatted(.currency(code: "USD").precision(.significantDigits(2)))
            : value.formatted(.currency(code: "USD").precision(.fractionLength(2)))
    }

    /// A figure of the lead measure.
    static func figure(_ value: Double, _ measure: UsageMeasure) -> String {
        switch measure {
        case .cost: cost(value)
        case .requests: Int(value.rounded()).formatted()
        }
    }

    static func measure(_ measure: UsageMeasure) -> String {
        switch measure {
        case .cost: String(localized: "Cost")
        case .requests: String(localized: "Requests")
        }
    }

    static func average(_ size: UsageBucketSize) -> String {
        size == .month ? String(localized: "Monthly Average") : String(localized: "Daily Average")
    }

    static func total(_ measure: UsageMeasure) -> String {
        switch measure {
        case .cost: String(localized: "Total Cost")
        case .requests: String(localized: "Total Requests")
        }
    }

    /// "12% more than the week before".
    static func change(_ change: Double, period: UsagePeriod) -> String {
        let share = abs(change).formatted(.percent.precision(.fractionLength(0)))
        let before = period == .month ? String(localized: "month") : String(localized: "week")
        return change >= 0
            ? String(localized: "\(share) more than the \(before) before")
            : String(localized: "\(share) less than the \(before) before")
    }

    static func unpriced(_ calls: Int) -> String {
        String(localized: "\(calls) calls have no price")
    }

    static func tokens(_ value: Int) -> String {
        value.formatted(.number.notation(.compactName))
    }

    static func bucketDay(_ date: Date, _ size: UsageBucketSize) -> String {
        size == .month
            ? date.formatted(.dateTime.month(.wide).year()) : date.formatted(.dateTime.weekday(.wide).day().month())
    }

    static func source(_ source: PriceSource) -> String {
        switch source {
        case .free: String(localized: "Free")
        case .yours: String(localized: "You")
        case .catalog: String(localized: "models.dev")
        case .none: String(localized: "No price")
        }
    }

    /// A rate per million tokens or per minute, or a dash when there is none.
    static func rate(_ value: Double?) -> String {
        value.map(cost) ?? "—"
    }

    static func problem(_ problem: PriceProblem) -> String {
        switch problem {
        case .negativeRate: String(localized: "Rates are numbers of 0 or more.")
        case .ratesApart: String(localized: "Enter both the input and output rates, or only the audio rate.")
        }
    }

    static func duration(_ ms: Double?) -> String {
        guard let ms else { return "—" }
        return Duration.milliseconds(ms).formatted(.units(allowed: [.seconds, .milliseconds], width: .narrow))
    }
}

/// Analytics' bars: one bar per bucket, stacked by part, with an Other layer; a picked bar is marked. Shared by the
/// lead card, the Requests card and a part's page.
struct UsageBars: View {
    struct Layer: Identifiable {
        let start: Date
        let part: String
        let value: Double
        var id: String { "\(start.timeIntervalSince1970)-\(part)" }
    }

    let layers: [Layer]
    let size: UsageBucketSize
    /// The parts' names in the colours' order, for the scale.
    let parts: [String]
    /// The last part is Other (muted).
    var endsWithOther = false
    var height: CGFloat = Layout.chartHeight
    var picked: Binding<Date?>?

    var body: some View {
        Chart(layers) { layer in
            BarMark(
                x: .value(String(localized: "Day"), layer.start, unit: size == .month ? .month : .day),
                y: .value(String(localized: "Value"), layer.value)
            )
            .foregroundStyle(by: .value(String(localized: "Part"), layer.part))
        }
        .chartForegroundStyleScale(domain: parts, range: Self.colors(count: parts.count, endsWithOther: endsWithOther))
        .chartLegend(.hidden)
        .chartXSelection(value: picked ?? .constant(nil))
        .frame(height: height)
    }

    /// The parts' colours in order; Other, when it ends the list, muted.
    static func colors(count: Int, endsWithOther: Bool) -> [Color] {
        guard endsWithOther else { return Array(Palette.categories.prefix(count)) }
        return Array(Palette.categories.prefix(max(0, count - 1))) + (count > 0 ? [Palette.tertiaryText] : [])
    }
}
