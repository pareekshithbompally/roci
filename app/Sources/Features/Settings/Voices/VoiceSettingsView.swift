#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Default Models › Voice: every voice there is to choose from, this Mac's first, a few of each maker's.
    struct VoiceSettingsView: View {
        let defaults: DefaultModelsViewModel
        let voices: VoicesViewModel
        let onDevice: OnDeviceViewModel
        /// Opens a company's page in Providers, where its key is added.
        let addKey: (_ provider: String) -> Void

        /// How many of a maker's voices show here; the rest are on its own page.
        private static let firstCount = 3

        var body: some View {
            let makers = defaults.voiceMakers
            let companies = makers.companies.filter { maker in
                maker.pickEngine(inUse: defaults.readAloud.engine).map { !voices.hasNothing($0) } ?? false
            }
            SettingsPage(VoiceWords.title, failure: defaults.saving.failure) {
                goneNote(makers)
                SettingsSection(
                    String(localized: "This Mac"),
                    footer: String(localized: "Free and private. Nothing leaves this Mac."),
                    failure: makers.onMac.lazy.compactMap { note($0).failure }.first
                ) {
                    ForEach(makers.onMac) { firstVoices($0) }
                    ForEach(makers.downloads, id: \.value) { download($0) }
                    ForEach(makers.onMac) { allVoices($0) }
                }
                ForEach(companies) { company($0) }
                ForEach(makers.keyless) { keyless($0) }
                if !companies.isEmpty {
                    SettingsSection(
                        footer: String(
                            localized:
                                "Playing a cloud voice sends one short sentence to its company, paid with your key.")
                    ) {}
                }
            }
            .task(id: engines(makers)) { await loadAll(engines(makers)) }
            .onDisappear { voices.stop() }
        }

        /// The chosen voice, when its company dropped it: it stays chosen until the user picks another.
        @ViewBuilder private func goneNote(_ makers: VoiceMakers) -> some View {
            let engine = defaults.readAloud.engine
            if let gone = voices.lists[engine]?.gone {
                SettingsSection {
                    SettingsRow(VoiceWords.chosen, failure: VoiceWords.gone(gone, from: makers.find(engine)))
                }
            }
        }

        private func company(_ maker: VoiceMaker) -> some View {
            let engine = maker.pickEngine(inUse: defaults.readAloud.engine)
            let note = note(maker)
            return LoadingGate(isLoading: engine.map(voices.isLoading) ?? false) { show in
                SettingsSection(maker.title, footer: note.footer, failure: note.failure) {
                    if show == .placeholder {
                        SettingsPlaceholderRows(count: Self.firstCount)
                    } else {
                        firstVoices(maker)
                        allVoices(maker)
                    }
                }
            }
        }

        private func note(_ maker: VoiceMaker) -> VoiceListNote {
            VoiceListNote(engine: maker.pickEngine(inUse: defaults.readAloud.engine), voices: voices)
        }

        @ViewBuilder private func firstVoices(_ maker: VoiceMaker) -> some View {
            if let engine = maker.pickEngine(inUse: defaults.readAloud.engine) {
                let chosen = voices.findChosen(defaults.readAloud, in: engine)
                let first = voices.listFirst(Self.firstCount, of: engine, chosen: chosen)
                ForEach(first) {
                    VoiceRow(
                        voice: $0, engine: engine, model: maker.isDownloaded ? maker.title : nil, defaults: defaults,
                        voices: voices)
                }
            }
        }

        /// The way to a maker's own page, when it has more than shows here.
        @ViewBuilder private func allVoices(_ maker: VoiceMaker) -> some View {
            let count =
                maker.pickEngine(inUse: defaults.readAloud.engine).flatMap { voices.lists[$0]?.voices.count } ?? 0
            if count > Self.firstCount || maker.models.count > 1 {
                SettingsLink(
                    VoiceWords.all(count, of: maker), glyph: maker.logo.map(Glyph.logo),
                    value: VoiceMakerRoute(id: maker.id))
            }
        }

        private func keyless(_ maker: KeylessVoiceMaker) -> some View {
            SettingsSection(maker.title) {
                SettingsAction(String(localized: "Add API Key"), glyph: .logo(maker.logo)) { addKey(maker.id) }
            }
        }

        private func download(_ choice: ModelChoice) -> some View {
            SettingsRow(
                choice.label, detail: String(localized: "Not downloaded"),
                failure: onDevice.downloadFailures[choice.value]
            ) {
                if let fraction = onDevice.progress[choice.value] {
                    DownloadProgress(
                        name: choice.label, fraction: fraction, cancel: { await onDevice.cancel(choice.value) })
                } else {
                    IconButton(
                        "arrow.down.circle", help: String(localized: "Download \(choice.label)"), tone: .accent
                    ) { Task { await onDevice.download(choice.value) } }
                }
            }
        }

        /// The engine each maker's voices are shown for; choosing a voice elsewhere can change one.
        private func engines(_ makers: VoiceMakers) -> [ReadAloudEngine] {
            makers.all.compactMap { $0.pickEngine(inUse: defaults.readAloud.engine) }
        }

        /// Every maker's voices at once: a slow company holds up no other.
        private func loadAll(_ engines: [ReadAloudEngine]) async {
            await withTaskGroup { group in
                for engine in engines {
                    group.addTask { await voices.load(engine) }
                }
            }
        }
    }

    /// What a list of voices says about itself: how old it is when it couldn't be asked for again, or why there is none.
    @MainActor struct VoiceListNote {
        let footer: String?
        let failure: String?

        init(engine: ReadAloudEngine?, voices: VoicesViewModel) {
            guard let engine, let reason = voices.failures[engine] else {
                (footer, failure) = (nil, nil)
                return
            }
            footer = voices.lists[engine].flatMap(VoiceWords.unrefreshed)
            // Offline, the list's date says enough; a refused key is the user's to put right.
            failure = footer != nil && reason.code == .network ? nil : reason.localizedDescription
        }
    }

    /// The Voice page.
    struct VoiceRoute: Hashable {}

    /// One maker's page, by its id.
    struct VoiceMakerRoute: Hashable {
        let id: String
    }
#endif
