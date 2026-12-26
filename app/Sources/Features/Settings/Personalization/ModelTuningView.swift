#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Personalization › Model Tuning: each downloaded on-device chat model's writing, memory and speed.
    struct ModelTuningView: View {
        let model: PersonalizationViewModel
        @State private var selected: String?
        @State private var showingAdvanced = false
        /// llama.cpp's memory estimates, by model, memory saver and context size.
        @State private var memoryFigures: [MemoryKey: Int] = [:]

        private var current: TuningModel? {
            model.tuning.models.first { $0.id == selected } ?? model.tuning.models.first
        }

        var body: some View {
            SettingsPage(
                String(localized: "Model Tuning"), failure: model.saving.failure, isLoading: !model.tuningLoaded,
                empty: current == nil ? noModels : nil
            ) {
                if let current { content(current) }
            }
            .sheet(isPresented: $showingAdvanced) {
                if let current {
                    AdvancedTuningSheet(model: model, tuned: current) { showingAdvanced = false }
                }
            }
            .task { await model.loadTuning() }
            .task(id: current.map { MemoryKey(model: $0.id, kv: $0.resolved.memorySaver ?? .f16, tokens: 0) }) {
                await measure()
            }
        }

        private var noModels: ListNote {
            ListNote(
                String(localized: "No On-Device Chat Models"), systemImage: "cpu",
                message: String(localized: "Download a chat model in Providers › On this device, then tune it here."))
        }

        @ViewBuilder private func content(_ m: TuningModel) -> some View {
            SettingsSection(
                String(localized: "Model"),
                footer: String(
                    localized:
                        "Each model keeps its own settings. They apply wherever it writes freely, as in chat; replies in a fixed format, like summaries, run to completion. Download chat models in Providers › On this device; pick which one Roci uses in Default Models."
                )
            ) {
                SettingsRow(m.name, detail: chips(m), glyph: .logo(BrandLogo.maker(m.maker))) {
                    if model.tuning.models.count > 1 {
                        Picker(String(localized: "Model"), selection: Binding(get: { m.id }, set: { selected = $0 })) {
                            ForEach(model.tuning.models) { Text($0.name).tag($0.id) }
                        }
                        .settingsMenu()
                    }
                }
            }
            SettingsSection(String(localized: "How it writes")) {
                SettingsMenuRow(
                    String(localized: "Style"), m.style, StyleChoice.allCases, label: PersonalizationWords.style
                ) { await model.tune(m.id, .style($0)) }
                SettingsMenuRow(
                    String(localized: "Avoid Repeating"), m.repeats, RepeatsChoice.allCases,
                    label: PersonalizationWords.repeats
                ) { await model.tune(m.id, .repeats($0)) }
                SettingsMenuRow(
                    String(localized: "Longest Reply"), m.resolved.replyTokens, model.tuning.replyTokensOptions,
                    label: PersonalizationWords.replyTokens
                ) { await model.tune(m.id, .replyTokens($0)) }
                if m.reasoning {
                    SettingsMenuRow(
                        String(localized: "Thinking Budget"), m.resolved.thinkingTokens,
                        model.tuning.thinkingTokensOptions,
                        label: PersonalizationWords.thinkingTokens
                    ) { await model.tune(m.id, .thinkingTokens($0)) }
                }
            }
            SettingsSection(
                String(localized: "Memory and Speed"),
                footer: String(
                    localized:
                        "Memory figures are llama.cpp’s own estimate for this model’s conversation memory and working space (the model file itself is read from disk as needed)."
                )
            ) {
                SettingsMenuRow(
                    String(localized: "Context Size"), m.resolved.contextTokens, m.contextOptions,
                    label: { tokens in
                        let k = String(localized: "\(tokens / 1024)K tokens")
                        let key = MemoryKey(model: m.id, kv: m.resolved.memorySaver ?? .f16, tokens: tokens)
                        return memoryFigures[key].map { k + " · " + $0.formatted(.byteCount(style: .memory)) } ?? k
                    }
                ) { await model.tune(m.id, .contextTokens($0)) }
                SettingsMenuRow(
                    String(localized: "Memory Saver"), m.resolved.memorySaver ?? .f16, KvType.allCases,
                    label: PersonalizationWords.memorySaver
                ) { await model.tune(m.id, .memorySaver($0)) }
                if m.drafts {
                    SettingsRow(String(localized: "Speed-Up")) {
                        Toggle(
                            String(localized: "Speed-Up"),
                            isOn: .saving(m.resolved.speedUp) { await model.tune(m.id, .speedUp($0)) }
                        )
                        .settingsSwitch()
                    }
                }
                if model.restartPending {
                    SettingsRow(String(localized: "On-Device Engine"), detail: String(localized: "Restart to apply")) {
                        Button(String(localized: "Restart")) { Task { await model.restartEngine() } }
                    }
                }
            }
            SettingsSection {
                SettingsAction(String(localized: "Advanced")) { showingAdvanced = true }
                SettingsAction(String(localized: "Restore Defaults")) { Task { await model.tune(m.id, .restore) } }
                    .disabled(!m.tuned)
            }
        }

        private func chips(_ m: TuningModel) -> String {
            var parts = [m.bytes.formatted(.byteCount(style: .file))]
            if let quant = m.quant { parts.append(quant) }
            if let max = m.maxContext { parts.append(String(localized: "\(max / 1024)K context")) }
            if m.drafts { parts.append(String(localized: "Speed-up")) }
            return parts.joined(separator: " · ")
        }

        /// llama.cpp's memory estimate for each context size of the model, at its memory saver.
        private func measure() async {
            guard let m = current else { return }
            let kv = m.resolved.memorySaver ?? .f16
            for tokens in m.contextOptions {
                let key = MemoryKey(model: m.id, kv: kv, tokens: tokens)
                if memoryFigures[key] == nil, let bytes = await model.memory(of: m.id, tokens: tokens, kv: kv) {
                    memoryFigures[key] = bytes
                }
            }
        }
    }

    /// What a memory estimate is for.
    private struct MemoryKey: Hashable {
        let model: String
        let kv: KvType
        let tokens: Int
    }

    /// Advanced — {model}: the exact sampling and repeat values behind Style and Avoid Repeating.
    struct AdvancedTuningSheet: View {
        let model: PersonalizationViewModel
        let tuned: TuningModel
        let done: () -> Void

        var body: some View {
            FormSheet(
                String(localized: "Advanced — \(tuned.name)"), action: String(localized: "Done"), onCancel: done,
                onSubmit: done
            ) {
                ScrollView {
                    VStack(alignment: .leading, spacing: Layout.sectionGap) {
                        group(
                            String(localized: "Sampling"),
                            footer: String(
                                localized: "The exact values behind Style. Changing one here shows Style as Custom."),
                            keys: [.temp, .topP, .topK, .minP])
                        group(
                            String(localized: "Repeats"),
                            footer: String(localized: "The exact values behind Avoid Repeating."),
                            keys: [.repeatPenalty, .presencePenalty, .frequencyPenalty, .dryMultiplier, .repeatLastN])
                    }
                }
                .frame(height: Layout.tallSheetHeight)
            }
        }

        private func group(_ title: String, footer: String, keys: [SamplingKey]) -> some View {
            SettingsSection(title, footer: footer) {
                ForEach(keys, id: \.self) { key in
                    if let index = model.tuning.sampling.firstIndex(where: { $0.key == key }),
                        index < tuned.samplingValues.count
                    {
                        slider(model.tuning.sampling[index], value: tuned.samplingValues[index])
                    }
                }
            }
        }

        private func slider(_ range: SamplingRange, value: Double) -> some View {
            TuningSlider(range: range, saved: value) { new in
                Task { await model.tune(tuned.id, .sampling(range.key, value: new)) }
            }
        }
    }

    /// An Advanced slider: follows the drag locally and saves once, when it is let go.
    private struct TuningSlider: View {
        let range: SamplingRange
        let saved: Double
        let save: (Double) -> Void
        @State private var value = 0.0

        var body: some View {
            let words = PersonalizationWords.sampling(range.key)
            SettingsRow(words.label, detail: value.formatted(.number.precision(.fractionLength(0...2)))) {
                Slider(value: $value, in: range.min...range.max, step: range.step) { editing in
                    if !editing, value != saved { save(value) }
                }
                .frame(width: Layout.settingsField)
                .help(words.help)
            }
            .onAppear { value = saved }
            .onChange(of: saved) { _, new in value = new }
        }
    }
#endif
