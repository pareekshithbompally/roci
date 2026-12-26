#if os(macOS)
    import Client
    import SwiftUI
    import UI

    // MARK: A model or use case

    /// One model's or use case's usage in the period: its own bars, its lead figure, what it pairs with, and its facts.
    struct UsagePartView: View {
        let model: AnalyticsViewModel
        let key: String

        private var part: UsagePart? { model.report.parts.first { $0.key == key } }

        var body: some View {
            SettingsPage(
                title, failure: model.saving.failure, isLoading: model.part == nil && model.saving.failure == nil
            ) {
                if let page = model.part { content(page) }
            }
            .task(id: key) { await model.loadPart(key) }
        }

        private var title: String { part.map(AnalyticsWords.part) ?? AnalyticsWords.useCase(key) }

        @ViewBuilder private func content(_ page: UsagePartPage) -> some View {
            SettingsSection(AnalyticsWords.measure(page.measure)) {
                UsageBars(
                    layers: page.buckets.map {
                        UsageBars.Layer(start: $0.startAt, part: key, value: $0.value)
                    },
                    size: page.bucketSize, measure: page.measure, parts: [key], names: [key: title],
                    height: Layout.smallChartHeight
                )
                .padding(Spacing.medium)
                SettingsRow(AnalyticsWords.average(page.bucketSize)) {
                    SettingsValue(AnalyticsWords.figure(page.average, page.measure))
                }
                SettingsRow(AnalyticsWords.total(page.measure)) {
                    SettingsValue(AnalyticsWords.figure(page.total, page.measure))
                }
            }
            if !page.pairs.isEmpty {
                SettingsSection(part?.model == nil ? String(localized: "Models") : String(localized: "Used For")) {
                    ForEach(page.pairs) { pair in
                        SettingsRow(AnalyticsWords.part(pair), detail: pair.model.map(AnalyticsWords.provider)) {
                            SettingsValue(
                                AnalyticsWords.figure(pair.value, page.measure))
                        }
                    }
                }
            }
            SettingsSection(String(localized: "Info")) {
                if let name = part?.model {
                    SettingsRow(String(localized: "Provider")) { SettingsValue(name.providerTitle) }
                }
                SettingsRow(String(localized: "Requests")) { SettingsValue(page.calls.formatted()) }
                SettingsRow(String(localized: "Tokens")) {
                    SettingsValue(
                        String(localized: "\(AnalyticsWords.tokens(page.inputTokens)) in")
                            + MenuOption.factSeparator
                            + String(localized: "\(AnalyticsWords.tokens(page.outputTokens)) out"))
                }
                if page.audioSeconds > 0 {
                    SettingsRow(String(localized: "Audio")) {
                        SettingsValue(Duration.seconds(page.audioSeconds).formatted(.units(width: .abbreviated)))
                    }
                }
                SettingsRow(String(localized: "Cost per Request")) {
                    SettingsValue(page.costPerRequest.map(AnalyticsWords.cost) ?? String(localized: "No price"))
                }
                if let price = page.price {
                    SettingsRow(String(localized: "Price"), detail: AnalyticsWords.source(price.source)) {
                        SettingsValue(PricesView.rates(price.yours ?? price.catalog))
                    }
                }
            }
        }
    }

    // MARK: Tools

    /// The tools the AI used in the period: a sortable, searchable table.
    struct UsageToolsView: View {
        let model: AnalyticsViewModel
        @State private var query = ""
        @State private var order = [KeyPathComparator(\ToolUsage.calls, order: .reverse)]

        private var rows: [ToolUsage] {
            let typed = query.trimmingCharacters(in: .whitespaces)
            let shown =
                typed.isEmpty ? model.tools : model.tools.filter { $0.tool.localizedCaseInsensitiveContains(typed) }
            return shown.sorted(using: order)
        }

        var body: some View {
            SettingsPage(String(localized: "Tools the AI Used"), failure: model.saving.failure) {
                SettingsSection {
                    SettingsTable(
                        count: rows.count,
                        searchPrompt: model.tools.isEmpty ? nil : String(localized: "Search tools"), query: $query,
                        note: model.tools.isEmpty
                            ? String(localized: "No tool calls in this period.") : String(localized: "No matches")
                    ) {
                        Table(rows, sortOrder: $order) {
                            TableColumn(String(localized: "Tool"), value: \.tool)
                            TableColumn(String(localized: "Calls"), value: \.calls) { Text($0.calls.formatted()) }
                            TableColumn(String(localized: "Failed"), value: \.failed) { Text($0.failed.formatted()) }
                            TableColumn(String(localized: "Avg time")) { Text(AnalyticsWords.duration($0.avgMs)) }
                            TableColumn(String(localized: "Last used"), value: \.lastUsedAt) {
                                Text($0.lastUsedAt.formatted(.relative(presentation: .named)))
                            }
                        }
                    }
                }
            }
            .task { await model.loadTools() }
        }
    }

    // MARK: Prices

    /// Every used or saved model with its price and where it comes from; a model you can price opens the price form.
    struct PricesView: View {
        enum Scope: Hashable, CaseIterable { case all, unknown, yours }

        let model: AnalyticsViewModel
        @State private var scope = Scope.all
        @State private var query = ""
        @State private var selection: String?
        @State private var editing: PriceRow?

        private var rows: [PriceRow] {
            let typed = query.trimmingCharacters(in: .whitespaces)
            return model.prices.filter { row in
                let inScope =
                    switch scope {
                    case .all: true
                    case .unknown: row.source == .none
                    case .yours: row.source == .yours
                    }
                return inScope
                    && (typed.isEmpty || row.name.label.localizedCaseInsensitiveContains(typed)
                        || row.name.providerTitle.localizedCaseInsensitiveContains(typed))
            }
        }

        var body: some View {
            SettingsPage(
                String(localized: "Prices"), failure: model.saving.failure
            ) {
                SettingsSection(
                    footer: String(
                        localized:
                            "Prices per million tokens, and per minute of audio for speech billed by the minute. A price you set is used instead of models.dev’s and also prices that model’s earlier calls."
                    )
                ) {
                    SettingsRow(String(localized: "Show")) {
                        SegmentedChoice(
                            String(localized: "Show"), selection: $scope,
                            options: [
                                (.all, String(localized: "All")), (.unknown, String(localized: "No price")),
                                (.yours, String(localized: "Yours")),
                            ])
                    }
                    SettingsTable(
                        count: rows.count, rowHeight: Layout.tableTwoLineRow,
                        searchPrompt: model.prices.isEmpty ? nil : String(localized: "Search models or providers"),
                        query: $query,
                        note: model.prices.isEmpty
                            ? String(localized: "No paid models yet. Models you use and add show here.")
                            : String(localized: "No matches")
                    ) {
                        Table(rows, selection: $selection) {
                            TableColumn(String(localized: "Model")) { row in
                                VStack(alignment: .leading) {
                                    Text(row.name.label)
                                    Text(row.name.providerTitle).font(Typography.caption).foregroundStyle(.secondary)
                                }
                            }
                            TableColumn(String(localized: "Input $ / 1M")) { rateCell($0, \.inputPer1m) }
                            TableColumn(String(localized: "Output $ / 1M")) { rateCell($0, \.outputPer1m) }
                            TableColumn(String(localized: "Audio $ / min")) { row in
                                let price = row.yours ?? row.catalog
                                Text(AnalyticsWords.rate(price?.perMinute))
                                    .foregroundStyle(row.yours == nil ? .secondary : .primary)
                            }
                            TableColumn(String(localized: "Source")) { Text(AnalyticsWords.source($0.source)) }
                        }
                        .contextMenu(forSelectionType: String.self) { ids in
                            Button(String(localized: "Edit Price…")) { edit(ids) }
                                .disabled(row(ids)?.editable != true)
                        } primaryAction: { ids in
                            edit(ids)
                        }
                    }
                    SettingsAction(String(localized: "Edit Price…")) { edit(selection.map { [$0] } ?? []) }
                        .disabled(selection.flatMap { row([$0]) }?.editable != true)
                }
            }
            .sheet(item: $editing) { row in PriceSheet(model: model, row: row) { editing = nil } }
            .task { await model.loadPrices() }
        }

        private func row(_ ids: Set<String>) -> PriceRow? { rows.first { ids.contains($0.id) } }

        /// Opens the price form for the chosen row, when it can be priced.
        private func edit(_ ids: Set<String>) {
            if let row = row(ids), row.editable { editing = row }
        }

        /// A token rate: yours in the primary colour, models.dev's muted, else a dash; free models read Free.
        private func rateCell(_ row: PriceRow, _ rate: KeyPath<ModelPrice, Double>) -> some View {
            let price = row.yours ?? row.catalog
            let text = row.source == .free ? AnalyticsWords.source(.free) : AnalyticsWords.rate(price?[keyPath: rate])
            return Text(text).foregroundStyle(row.yours == nil ? .secondary : .primary)
        }

        /// "$1.00 / $2.00", or the per-minute rate alone.
        static func rates(_ price: ModelPrice?) -> String {
            guard let price else { return AnalyticsWords.source(.none) }
            if price.inputPer1m == 0, price.outputPer1m == 0, let perMinute = price.perMinute {
                return String(localized: "\(AnalyticsWords.cost(perMinute)) / min")
            }
            return AnalyticsWords.cost(price.inputPer1m) + " / " + AnalyticsWords.cost(price.outputPer1m)
        }
    }

    /// A model's price: three rates, starting from yours or models.dev's; Rust checks them as they're typed.
    struct PriceSheet: View {
        let model: AnalyticsViewModel
        let row: PriceRow
        let done: () -> Void
        @State private var input: Double?
        @State private var output: Double?
        @State private var perMinute: Double?
        @State private var busy = false

        private var problem: PriceProblem? {
            model.checkPrice(inputPer1m: input, outputPer1m: output, perMinute: perMinute)
        }

        private var start: ModelPrice? { row.yours ?? row.catalog }

        var body: some View {
            FormSheet(
                row.name.label, action: String(localized: "Save"), isBusy: busy,
                canSubmit: problem == nil,
                isDirty: input != start?.inputPer1m || output != start?.outputPer1m || perMinute != start?.perMinute,
                failure: problem.map(AnalyticsWords.problem), leading: row.yours == nil ? nil : catalogPrice,
                onCancel: done, onSubmit: save
            ) {
                SettingsSection(String(localized: "Price")) {
                    field(String(localized: "Input $ / 1M"), $input)
                    field(String(localized: "Output $ / 1M"), $output)
                    field(String(localized: "Audio $ / min"), $perMinute)
                }
            }
            .onAppear {
                input = start?.inputPer1m
                output = start?.outputPer1m
                perMinute = start?.perMinute
            }
        }

        /// Drops the user's own price for the catalog's.
        private var catalogPrice: FormSheetButton {
            FormSheetButton(String(localized: "Use models.dev Price")) {
                Task {
                    busy = true
                    if await model.setPrice(row, input: nil, output: nil, perMinute: nil) { done() }
                    busy = false
                }
            }
        }

        private func field(_ title: String, _ value: Binding<Double?>) -> some View {
            SettingsRow(title) {
                TextField(title, value: value, format: .number)
                    .textFieldStyle(.roundedBorder)
                    .labelsHidden()
                    .frame(width: Layout.settingsField)
            }
        }

        private func save() {
            Task {
                busy = true
                if await model.setPrice(row, input: input, output: output, perMinute: perMinute) { done() }
                busy = false
            }
        }
    }
#endif
