/// A chart, headline figures or a table the `roci_chart` tool drew, shown in the reply where it ran.
public enum ResultView: Sendable, Hashable {
    public struct Source: Sendable, Hashable {
        public var name: String
        public var url: String?

        public init(name: String, url: String? = nil) {
            self.name = name
            self.url = url
        }
    }

    public struct Series: Sendable, Hashable {
        public var name: String
        public var values: [Double]

        public init(name: String, values: [Double]) {
            self.name = name
            self.values = values
        }
    }

    public struct Stat: Sendable, Hashable {
        public var label: String
        public var value: String
        public var change: String?

        public init(label: String, value: String, change: String? = nil) {
            self.label = label
            self.value = value
            self.change = change
        }
    }

    case chart(title: String, source: Source, chartType: String, labels: [String], series: [Series], unit: String?)
    case stats(title: String, source: Source, stats: [Stat], asOf: String?)
    case table(title: String, source: Source, columns: [String], rows: [[String]])

    public var title: String {
        switch self {
        case .chart(let title, _, _, _, _, _), .stats(let title, _, _, _), .table(let title, _, _, _): title
        }
    }
}
