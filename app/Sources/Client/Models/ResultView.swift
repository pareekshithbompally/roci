/// A chart, headline figures or a table the `show` tool drew, shown in the reply where it ran.
public enum ResultView: Decodable, Sendable, Hashable {
    public struct Source: Decodable, Sendable, Hashable {
        public var name: String
        public var url: String?
    }

    public struct Series: Decodable, Sendable, Hashable {
        public var name: String
        public var values: [Double]
    }

    public struct Stat: Decodable, Sendable, Hashable {
        public var label: String
        public var value: String
        public var change: String?
    }

    case chart(title: String, source: Source, chartType: String, labels: [String], series: [Series], unit: String?)
    case stats(title: String, source: Source, stats: [Stat], asOf: String?)
    case table(title: String, source: Source, columns: [String], rows: [[String]])

    private enum CodingKeys: String, CodingKey {
        case kind, title, source, chartType = "chart_type", labels, series, unit, stats, asOf = "as_of", columns, rows
    }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        let title = try container.decode(String.self, forKey: .title)
        let source = try container.decode(Source.self, forKey: .source)
        switch try container.decode(String.self, forKey: .kind) {
        case "chart":
            self = .chart(
                title: title, source: source, chartType: try container.decode(String.self, forKey: .chartType),
                labels: try container.decode([String].self, forKey: .labels),
                series: try container.decode([Series].self, forKey: .series),
                unit: try container.decodeIfPresent(String.self, forKey: .unit))
        case "stats":
            self = .stats(
                title: title, source: source, stats: try container.decode([Stat].self, forKey: .stats),
                asOf: try container.decodeIfPresent(String.self, forKey: .asOf))
        default:
            self = .table(
                title: title, source: source, columns: try container.decode([String].self, forKey: .columns),
                rows: try container.decode([[String]].self, forKey: .rows))
        }
    }

    public var title: String {
        switch self {
        case .chart(let title, _, _, _, _, _), .stats(let title, _, _, _), .table(let title, _, _, _): title
        }
    }
}
