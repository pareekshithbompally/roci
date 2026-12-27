import Charts
import Client
import SwiftUI
import UI

/// A chart, headline figures or a table the model showed, drawn natively.
struct ResultViewCard: View {
    let view: ResultView

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.medium) {
            Text(view.title).font(Typography.proseStrong)
            switch view {
            case .chart(_, let source, let chartType, let labels, let series, let unit):
                chart(type: chartType, labels: labels, series: series, unit: unit)
                    .frame(height: Layout.chartHeight)
                sourceLine(source)
            case .stats(_, let source, let stats, let asOf):
                HStack(alignment: .top, spacing: Spacing.xLarge) {
                    ForEach(stats, id: \.label) { stat in
                        VStack(alignment: .leading, spacing: Spacing.xSmall) {
                            Text(stat.label).font(Typography.caption).foregroundStyle(Palette.secondaryText)
                            Text(stat.value).font(Typography.title2).monospacedDigit()
                            if let change = stat.change {
                                Text(change).font(Typography.caption).foregroundStyle(Palette.secondaryText)
                            }
                        }
                    }
                }
                sourceLine(source, asOf: asOf)
            case .table(_, let source, let columns, let rows):
                ScrollView(.horizontal) {
                    Grid(alignment: .leading, horizontalSpacing: Spacing.large, verticalSpacing: Spacing.small) {
                        GridRow {
                            ForEach(columns, id: \.self) { Text($0).font(Typography.proseStrong) }
                        }
                        Divider()
                        ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                            GridRow { ForEach(Array(row.enumerated()), id: \.offset) { Text($0.element) } }
                        }
                    }
                }
                sourceLine(source)
            }
        }
        .padding(Spacing.large)
        .background(Palette.surface, in: .rect(cornerRadius: Radius.large))
        .textSelection(.enabled)
    }

    @ViewBuilder private func chart(type: String, labels: [String], series: [ResultView.Series], unit: String?)
        -> some View
    {
        let points = series.flatMap { line in
            zip(labels, line.values).map { (series: line.name, label: $0, value: $1) }
        }
        Chart(Array(points.enumerated()), id: \.offset) { _, point in
            switch type {
            case "line":
                LineMark(x: .value("Label", point.label), y: .value(unit ?? "Value", point.value))
                    .foregroundStyle(by: .value("Series", point.series))
            case "area":
                AreaMark(x: .value("Label", point.label), y: .value(unit ?? "Value", point.value))
                    .foregroundStyle(by: .value("Series", point.series))
            case "pie", "donut":
                SectorMark(angle: .value(unit ?? "Value", point.value), innerRadius: .ratio(type == "donut" ? 0.5 : 0))
                    .foregroundStyle(by: .value("Label", point.label))
            default:
                BarMark(x: .value("Label", point.label), y: .value(unit ?? "Value", point.value))
                    .foregroundStyle(by: .value("Series", point.series))
            }
        }
    }

    private func sourceLine(_ source: ResultView.Source, asOf: String? = nil) -> some View {
        HStack(spacing: Spacing.xSmall) {
            Text("Source:")
            if let url = source.url.flatMap(URL.init(string:)) {
                Link(source.name, destination: url).buttonStyle(.textLink)
            } else {
                Text(source.name)
            }
            if let asOf { Text("· \(asOf)") }
        }
        .font(Typography.caption)
        .foregroundStyle(Palette.secondaryText)
    }
}
