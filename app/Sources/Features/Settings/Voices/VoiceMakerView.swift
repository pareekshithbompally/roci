#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Voice › one maker: its model where it has several, then all its voices, searched and kept to one language.
    struct VoiceMakerView: View {
        let maker: VoiceMaker
        let defaults: DefaultModelsViewModel
        let voices: VoicesViewModel
        /// The model picked here, before one of its voices is; nil: the one in use, else its first.
        @State private var picked: ReadAloudEngine?
        @State private var query = ""
        @State private var language: String?

        /// The rows that stand in for a list being loaded.
        private static let placeholderCount = 8

        var body: some View {
            let engine = picked ?? maker.pickEngine(inUse: defaults.readAloud.engine)
            let note = VoiceListNote(engine: engine, voices: voices)
            SettingsPage(maker.title, failure: defaults.saving.failure) {
                if maker.models.count > 1 { modelSection(engine) }
                if let engine {
                    let list = voices.lists[engine]
                    HStack(spacing: Spacing.small) {
                        SearchField(prompt(list), text: $query)
                        languageMenu(list)
                    }
                    LoadingGate(isLoading: voices.isLoading(engine)) { show in
                        SettingsSection(footer: note.footer, failure: note.failure, isLong: true) {
                            if show == .placeholder {
                                SettingsPlaceholderRows(count: Self.placeholderCount)
                            } else {
                                rows(list, engine: engine)
                            }
                        }
                    }
                }
            }
            .task(id: engine) {
                language = nil
                if let engine { await voices.load(engine) }
            }
            .onDisappear { voices.stop() }
        }

        private func modelSection(_ engine: ReadAloudEngine?) -> some View {
            SettingsSection {
                SettingsMenuRow(
                    String(localized: "Model"), engine, maker.models.map(\.engine),
                    label: { engine in maker.models.first { $0.engine == engine }?.label ?? "" },
                    save: { picked = $0 })
            }
        }

        @ViewBuilder private func rows(_ list: VoiceList?, engine: ReadAloudEngine) -> some View {
            let shown = (list?.voices ?? []).filter(matches)
            ForEach(shown) { VoiceRow(voice: $0, engine: engine, defaults: defaults, voices: voices) }
            if shown.isEmpty {
                if let typed, list?.source == .builtIn {
                    VoiceRow(
                        voice: Voice(id: typed, name: typed, origin: .typed), engine: engine, defaults: defaults,
                        voices: voices)
                } else {
                    SettingsRow(String(localized: "No voices found"))
                }
            }
        }

        private func prompt(_ list: VoiceList?) -> String {
            list?.source == .builtIn
                ? String(localized: "Search voices, or type a voice’s ID") : String(localized: "Search voices")
        }

        @ViewBuilder private func languageMenu(_ list: VoiceList?) -> some View {
            let codes = Set((list?.voices ?? []).flatMap(\.languages))
            if codes.count > 1 {
                Picker(String(localized: "Language"), selection: $language) {
                    Text("All languages").tag(String?.none)
                    ForEach(codes.sorted(using: KeyPathComparator(\.self.languageName)), id: \.self) {
                        Text($0.languageName).tag(String?.some($0))
                    }
                }
                .settingsMenu()
            }
        }

        private var typed: String? {
            let text = query.trimmingCharacters(in: .whitespaces)
            return text.isEmpty ? nil : text
        }

        private func matches(_ voice: Voice) -> Bool {
            guard language.map(voice.languages.contains) ?? true else { return false }
            guard let typed else { return true }
            let words = [voice.name, voice.id, VoiceWords.detail(voice) ?? ""]
            return words.contains { $0.localizedCaseInsensitiveContains(typed) }
        }
    }

    extension String {
        /// A language code's name, as the app writes it.
        fileprivate var languageName: String { PersonalizationWords.language(self) }
    }
#endif
