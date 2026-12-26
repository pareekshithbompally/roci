#if os(macOS)
    import Charts
    import Client
    import SwiftUI
    import UI

    /// Settings › Analytics: the period, the lead card, Most Used, Requests and Tokens, then Tools and Prices.
    struct AnalyticsSettingsView: View {
        let model: AnalyticsViewModel
        let header: PaneHeader
        @State private var showingAll = false

        var body: some View {
            SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
                periodSection
                if model.report.neverUsed {
                    EmptyState(
                        String(localized: "No Usage Yet"), systemImage: "chart.bar",
                        message: String(localized: "Start a chat or transcribe a recording to see it here."))
                } else if model.report.totalCalls == 0 {
                    SettingsSection { SettingsRow(String(localized: "No usage in this period.")) }
                } else {
                    leadSection
                    mostUsedSection
                    if model.report.measure == .cost { requestsSection }
                    tokensSection
                }
                pagesSection
            }
            .navigationDestination(for: AnalyticsViewModel.Route.self) { route in
                switch route {
                case .part(let key): UsagePartView(model: model, key: key)
                case .tools: UsageToolsView(model: model)
                case .prices: PricesView(model: model)
                }
            }
            .task { await model.load() }
        }

        private var report: UsageReport { model.report }

        // MARK: Period

        private var periodSection: some View {
            SettingsSection {
                SettingsRow(String(localized: "Period")) {
                    SegmentedChoice(
                        String(localized: "Period"), selection: .saving(model.period) { await model.setPeriod($0) },
                        options: UsagePeriod.allCases.map { ($0, AnalyticsWords.period($0)) })
                }
                if model.period != .all {
                    SettingsRow(AnalyticsWords.periodName(report, period: model.period, offset: model.offset)) {
                        IconButton("chevron.left", help: String(localized: "Earlier")) {
                            Task { await model.step(back: true) }
                        }
                        IconButton("chevron.right", help: String(localized: "Later")) {
                            Task { await model.step(back: false) }
                        }
                        .disabled(!model.canStepForward)
                    }
                }
            }
        }

        // MARK: Lead

        /// The lead card: the picked bar's figure or the average, the stacked bars, the legend, the total and the change.
        private var leadSection: some View {
            let picked = model.pickedBucket
            return SettingsSection(
                AnalyticsWords.measure(report.measure),
                footer: report.measure == .cost && report.unpricedCalls > 0
                    ? AnalyticsWords.unpriced(report.unpricedCalls) : nil
            ) {
                VStack(alignment: .leading, spacing: Spacing.small) {
                    Text(
                        picked.map { AnalyticsWords.bucketDay($0.startAt, report.bucketSize) }
                            ?? AnalyticsWords.average(report.bucketSize)
                    )
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    Text(
                        AnalyticsWords.figure(
                            picked?.value ?? report.average,
                            report.measure)
                    )
                    .font(Typography.title1.monospacedDigit())
                    UsageBars(
                        layers: leadLayers, size: report.bucketSize, measure: report.measure, parts: partKeys,
                        names: partNames, picked: Binding(get: { model.picked }, set: { model.picked = $0 }))
                    legend
                }
                .padding(Spacing.medium)
                SettingsRow(AnalyticsWords.total(report.measure)) {
                    SettingsValue(AnalyticsWords.figure(report.total, report.measure))
                }
                if let change = report.change {
                    SettingsRow(AnalyticsWords.change(change, period: model.period))
                }
            }
        }

        /// The named parts' names, then Other.
        private var partKeys: [String] { model.namedParts.map(\.key) + [UsageBars.other] }

        /// Each key's name, for the legend and VoiceOver.
        private var partNames: [String: String] {
            Dictionary(uniqueKeysWithValues: model.namedParts.map { ($0.key, AnalyticsWords.part($0)) })
                .merging([UsageBars.other: String(localized: "Other")]) { first, _ in first }
        }

        private var leadLayers: [UsageBars.Layer] {
            let names = partKeys
            return report.buckets.flatMap { bucket in
                bucket.named.enumerated().map {
                    UsageBars.Layer(start: bucket.startAt, part: names[$0.offset], value: $0.element)
                }
                    + [UsageBars.Layer(start: bucket.startAt, part: names[names.count - 1], value: bucket.other)]
            }
        }

        private var legend: some View {
            HStack(spacing: Spacing.medium) {
                ForEach(Array(zip(partKeys, UsageBars.colors(for: partKeys))), id: \.0) { key, color in
                    Label {
                        Text(partNames[key] ?? key).font(Typography.caption).foregroundStyle(Palette.secondaryText)
                    } icon: {
                        Circle().fill(color).frame(width: Layout.legendDot, height: Layout.legendDot)
                    }
                }
            }
        }

        // MARK: Most used

        private var mostUsedSection: some View {
            let parts = showingAll ? report.parts : Array(report.parts.prefix(Self.mostUsedRows))
            let top = report.parts.first?.value ?? 0
            return SettingsSection(String(localized: "Most used")) {
                ForEach(parts) { part in
                    SettingsLink(
                        AnalyticsWords.part(part), detail: part.model.map(AnalyticsWords.provider),
                        value: AnalyticsViewModel.Route.part(key: part.key)
                    ) {
                        ProgressView(value: top > 0 ? part.value / top : 0)
                            .tint(Palette.accent)
                            .frame(width: Layout.meterWidth)
                        SettingsValue(AnalyticsWords.figure(part.value, report.measure))
                    }
                }
                SettingsAction(
                    model.split == .model ? String(localized: "Show Use Cases") : String(localized: "Show Models")
                ) {
                    Task { await model.setSplit(model.split == .model ? .useCase : .model) }
                }
                if report.parts.count > Self.mostUsedRows {
                    SettingsAction(showingAll ? String(localized: "Show Less") : String(localized: "Show More")) {
                        showingAll.toggle()
                    }
                }
            }
        }

        /// How many parts Most Used lists before Show More (the old app's).
        private static let mostUsedRows = 5

        // MARK: Requests and tokens

        /// The Requests chart's one series.
        private static let requests = "requests"

        private var requestsSection: some View {
            SettingsSection(String(localized: "Requests")) {
                SettingsRow(AnalyticsWords.average(report.bucketSize)) {
                    SettingsValue(Int(report.callsAverage.rounded()).formatted())
                }
                UsageBars(
                    layers: report.buckets.map {
                        UsageBars.Layer(start: $0.startAt, part: Self.requests, value: Double($0.calls))
                    },
                    size: report.bucketSize, measure: .requests, parts: [Self.requests],
                    names: [Self.requests: String(localized: "Requests")], height: Layout.smallChartHeight
                )
                .padding(.horizontal, Spacing.medium)
                if let busiest = report.busiest.flatMap({
                    report.buckets.indices.contains($0) ? report.buckets[$0] : nil
                }) {
                    SettingsRow(
                        report.bucketSize == .month
                            ? String(localized: "Busiest Month") : String(localized: "Busiest Day")
                    ) {
                        SettingsValue(AnalyticsWords.bucketDay(busiest.startAt, report.bucketSize))
                    }
                }
                SettingsRow(String(localized: "Total Requests")) { SettingsValue(report.totalCalls.formatted()) }
            }
        }

        private var tokensSection: some View {
            SettingsSection(String(localized: "Tokens")) {
                SettingsRow(
                    AnalyticsWords.average(report.bucketSize),
                    detail: [
                        String(localized: "\(AnalyticsWords.tokens(report.inputTokens)) in"),
                        String(localized: "\(AnalyticsWords.tokens(report.outputTokens)) out"),
                        String(
                            localized: "\(report.cachedShare.formatted(.percent.precision(.fractionLength(0)))) cached"),
                    ].joined(separator: MenuOption.factSeparator)
                ) {
                    SettingsValue(AnalyticsWords.tokens(Int(report.tokensAverage.rounded())))
                }
                SettingsRow(String(localized: "Total Tokens")) {
                    SettingsValue(AnalyticsWords.tokens(report.inputTokens + report.outputTokens))
                }
            }
        }

        // MARK: Pages

        private var pagesSection: some View {
            SettingsSection {
                SettingsLink(
                    String(localized: "Tools the AI Used"), glyph: .symbol("wrench.and.screwdriver"),
                    value: AnalyticsViewModel.Route.tools
                ) {
                    SettingsValue(report.tools.formatted())
                }
                SettingsLink(
                    String(localized: "Prices"), glyph: .symbol("dollarsign.circle"),
                    value: AnalyticsViewModel.Route.prices
                ) {
                    if report.unpricedModels > 0 {
                        SettingsValue(String(localized: "\(report.unpricedModels) without a price"))
                    }
                }
            }
        }
    }
#endif
