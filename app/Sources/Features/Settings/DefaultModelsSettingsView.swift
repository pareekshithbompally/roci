#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Default Models: Pick your own (each job's model), then the sets that set every job in one step.
    struct DefaultModelsSettingsView: View {
        @Bindable var model: DefaultModelsViewModel
        let onDevice: OnDeviceViewModel
        let header: PaneHeader

        var body: some View {
            SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
                if model.chatModel.isEmpty && model.saving.isLoaded {
                    EmptyState(
                        String(localized: "No model set up"), systemImage: "sparkles",
                        message: String(localized: "Choose where Roci’s models run. You can change any job later."))
                }
                SettingsSection {
                    SettingsLink(
                        String(localized: "Pick your own"), detail: String(localized: "Choose each job’s model"),
                        glyph: .symbol("slider.horizontal.3"), value: PickYourOwnRoute()
                    ) {
                        SettingsValue(chatName)
                    }
                }
                setSection(.cloud, String(localized: "Cloud"))
                setSection(.local, String(localized: "Local"))
                setSection(.onDevice, String(localized: "On Device"))
            }
            .navigationDestination(for: PickYourOwnRoute.self) { _ in pickYourOwn }
            .navigationDestination(for: DefaultSetRoute.self) { route in
                if let set = model.sets.first(where: { $0.id == route.id }) {
                    DefaultSetView(model: model, defaults: set)
                }
            }
            .task { await model.load() }
            .followsSpeechModels(of: model, onDevice: onDevice)
        }

        /// Pick your own: each job's model on its own, beside the sets that set them all at once.
        private var pickYourOwn: some View {
            SettingsPage(String(localized: "Pick your own"), failure: model.saving.failure) {
                SettingsSection(
                    String(localized: "Conversation"), footer: String(localized: "The model new chats start with.")
                ) {
                    SettingsRow(String(localized: "Chat")) {
                        chatMenu(
                            String(localized: "Chat"), model.chatModel, none: String(localized: "None"),
                            choose: model.setChatModel)
                    }
                }
                SettingsSection(
                    String(localized: "Titles & follow-ups"),
                    footer: String(
                        localized:
                            "Once a reply is done, the chat’s own model names a new chat and suggests follow-ups. On-device models are too small for this: their chats are named by your first message."
                    )
                ) {
                    SettingsRow(String(localized: "Name chats automatically")) {
                        Toggle(
                            String(localized: "Name chats automatically"), isOn: .saving(model.titles, model.setTitles)
                        )
                        .settingsSwitch()
                    }
                    SettingsRow(String(localized: "Suggest follow-ups")) {
                        Toggle(
                            String(localized: "Suggest follow-ups"), isOn: .saving(model.followUps, model.setFollowUps)
                        )
                        .settingsSwitch()
                    }
                }
                speechSection
                SettingsSection(
                    String(localized: "Images"), footer: String(localized: "Used when you ask chat for an image.")
                ) {
                    SettingsRow(String(localized: "Image generation")) {
                        let ref: (ModelChoice) -> ModelRef? = { .init(provider: $0.provider, model: $0.modelId) }
                        let name =
                            model.image.map { model.imageChoices.choice($0)?.label ?? $0.model }
                            ?? String(localized: "Off")
                        ModelMenu(title: String(localized: "Image generation"), value: name) {
                            ModelMenuItems(
                                selection: model.image, leading: [(nil, String(localized: "Off"))],
                                groups: model.imageChoices.menuGroups(ref), choose: model.setImage)
                        } label: {
                            Text(name)
                        }
                        .settingsMenu()
                    }
                }
                meetingsSection
                searchSection
            }
        }

        /// The chat model's name, as Pick your own's row shows it.
        private var chatName: String {
            model.chatModel.isEmpty
                ? String(localized: "None") : model.chatChoices.choice(model.chatModel)?.label ?? model.chatModel
        }

        private var speechSection: some View {
            SettingsSection(
                String(localized: "Speech"),
                footer: String(
                    localized:
                        "Speech-to-text for transcripts, imports and dictation. Read aloud speaks replies; play a sample to hear a voice. Highlight each word times words for voices that don’t report them, by transcribing the spoken audio on this Mac."
                )
            ) {
                SettingsRow(String(localized: "Transcription")) {
                    SpeechModelMenu(String(localized: "Transcription"), model: model, onDevice: onDevice)
                }
                SettingsRow(String(localized: "Speech")) {
                    let engine: (ModelChoice) -> ReadAloudEngine = { .model(id: $0.value) }
                    let name: String =
                        if case .model(let id) = model.readAloudEngine {
                            model.speakChoices.choice(id)?.label ?? id
                        } else {
                            String(localized: "macOS voices")
                        }
                    ModelMenu(title: String(localized: "Speech"), value: name) {
                        ModelMenuItems(
                            selection: model.readAloudEngine,
                            leading: [(.systemVoices, String(localized: "macOS voices"))],
                            groups: model.speakChoices.menuGroups(engine), choose: model.setReadAloudEngine)
                    } label: {
                        Text(name)
                    }
                    .settingsMenu()
                }
                SettingsRow(String(localized: "Voice")) {
                    IconButton(
                        model.playing ? "stop.fill" : "play.fill",
                        help: model.playing ? String(localized: "Stop the sample") : String(localized: "Play a sample"),
                        tone: .accent
                    ) { Task { await model.playSample() } }
                    let voice = model.voices.first { $0.id == model.voice }?.name ?? String(localized: "Default")
                    SelectionMenu(
                        String(localized: "Voice"), value: voice, selection: .saving(model.voice, model.setVoice)
                    ) { option in
                        ForEach(model.voices) { voice in
                            option(voice.id) { MenuOption(voice.name, detail: voice.detail) }
                        }
                    } label: {
                        Text(voice)
                    }
                    .settingsMenu()
                    .disabled(model.voices.isEmpty)
                }
                SettingsRow(
                    String(localized: "Highlight each word"),
                    detail: model.wordTimingsAvailable
                        ? nil : String(localized: "Needs an on-device transcription model")
                ) {
                    Toggle(
                        String(localized: "Highlight each word"), isOn: .saving(model.wordTimings, model.setWordTimings)
                    )
                    .settingsSwitch()
                    .disabled(!model.wordTimingsAvailable)
                }
            }
        }

        private var meetingsSection: some View {
            SettingsSection(
                String(localized: "Meetings"),
                footer: String(localized: "Writes each meeting’s overview, decisions and action items.")
            ) {
                SettingsRow(String(localized: "Summaries")) {
                    chatMenu(
                        String(localized: "Summaries"), model.summaryModel, none: String(localized: "Same as Chat"),
                        choose: model.setSummaryModel)
                }
            }
        }

        /// Search's models as one item: the embedding model and the reranker download together, named in the footer.
        @ViewBuilder private var searchSection: some View {
            let models = onDevice.models(of: LocalModelKind.search)
            if !models.isEmpty {
                let names = models.map(\.name).formatted(.list(type: .and))
                SettingsSection(
                    String(localized: "Search"),
                    footer: String(
                        localized: "\(names), on this device: one finds passages by meaning, the other orders them.")
                ) {
                    SettingsRow(String(localized: "Search models")) {
                        if models.allSatisfy(\.installed) {
                            SettingsValue(String(localized: "Downloaded"))
                        } else if onDevice.isDownloading(models) {
                            DownloadProgress(
                                name: String(localized: "search models"), fraction: onDevice.fraction(models),
                                cancel: { await onDevice.cancel(models) })
                        } else {
                            IconButton(
                                "arrow.down.circle", help: String(localized: "Download search models"), tone: .accent
                            ) { Task { await onDevice.download(models) } }
                        }
                    }
                }
            }
        }
    }

    extension DefaultModelsSettingsView {
        /// One group's sets: each opens its page, which sets every job in one step.
        @ViewBuilder fileprivate func setSection(_ group: SetGroup, _ title: String) -> some View {
            let sets = model.sets.filter { $0.group == group }
            if !sets.isEmpty {
                SettingsSection(title, footer: DefaultSetWords.footer(group)) {
                    ForEach(sets) { set in
                        SettingsLink(
                            DefaultSetWords.title(set), detail: DefaultSetWords.detail(set),
                            glyph: .logo(BrandLogo.provider(set.provider)), value: DefaultSetRoute(id: set.id)
                        ) {
                            if set.inUse { SettingsValue(String(localized: "In Use")) }
                        }
                    }
                }
            }
        }

        /// A chat model menu (Chat, Summaries): `none` first, saved as "".
        fileprivate func chatMenu(
            _ title: String, _ value: String, none: String, choose: @escaping @MainActor (String) async -> Void
        ) -> some View {
            let name = value.isEmpty ? none : model.chatChoices.choice(value)?.label ?? value
            return ModelMenu(title: title, value: name) {
                ModelMenuItems(
                    selection: value, leading: [("", none)], groups: model.chatChoices.menuGroups(\.value),
                    choose: choose)
            } label: {
                Text(name)
            }
            .settingsMenu()
        }
    }

    /// A provider default set's page, by its id.
    struct DefaultSetRoute: Hashable {
        let id: String
    }

    /// The Pick your own page.
    struct PickYourOwnRoute: Hashable {}

    /// The words of a default set (Rust sends the facts).
    enum DefaultSetWords {
        static func title(_ set: DefaultSetRow) -> String {
            switch set.set {
            case .western: String(localized: "Western languages")
            case .indic: String(localized: "Indian languages")
            case nil: set.title
            }
        }

        /// Under the name: what it still needs, else the jobs it covers.
        static func detail(_ set: DefaultSetRow) -> String {
            if set.needsKey { return String(localized: "Add API key") }
            let jobs = [
                set.chat.map { _ in String(localized: "Chat") },
                set.transcription.map { _ in String(localized: "Transcription") },
                set.readAloud.map { _ in String(localized: "Read aloud") },
                set.images.map { _ in String(localized: "Images") },
            ]
            return jobs.compactMap { $0 }.joined(separator: MenuOption.factSeparator)
        }

        static func footer(_ group: SetGroup) -> String {
            switch group {
            case .cloud: String(localized: "Your own API key, paid to the provider per use.")
            case .local: String(localized: "A server running on this Mac: llama.cpp, Ollama or LM Studio.")
            case .onDevice: String(localized: "Private and offline. Models download once.")
            }
        }

        static func job(_ job: ModelChoiceJob) -> String {
            switch job {
            case .chat, .summary: String(localized: "Chat")
            case .transcription: String(localized: "Transcription")
            case .readAloud: String(localized: "Read aloud")
            case .image: String(localized: "Images")
            }
        }

        /// What a job runs on when the set has no model for it: what's set now stays.
        static func none(_ job: ModelChoiceJob) -> String {
            switch job {
            case .chat, .summary: String(localized: "Choose…")
            case .transcription: String(localized: "Keep current")
            case .readAloud: String(localized: "macOS voices")
            case .image: String(localized: "Off")
            }
        }
    }

    /// A set's page: its key while it has none, then each job's model, and the action that makes it the default.
    struct DefaultSetView: View {
        let model: DefaultModelsViewModel
        let defaults: DefaultSetRow
        /// The user's picks, by job, in place of the set's.
        @State private var choices: [ModelChoiceJob: JobOption] = [:]
        @State private var choosing: JobReview?

        var body: some View {
            let title = DefaultSetWords.title(defaults)
            let jobs = model.review.flatMap { $0.set == defaults.id ? $0.jobs : nil }
            SettingsPage(title, failure: model.saving.failure) {
                if defaults.needsKey {
                    SettingsSection(
                        String(localized: "Connection"),
                        footer: String(localized: "Paste your \(title) API key. It stays encrypted on this Mac.")
                    ) {
                        SettingsRow(String(localized: "API Key")) {
                            CommitField(String(localized: "Insert API Key"), text: "", secure: true) { key in
                                Task { await model.setKey(key, for: defaults) }
                            }
                            .frame(width: Layout.settingsField)
                        }
                    }
                } else {
                    // The kit's first load (docs/UI.md §6): placeholder rows only if the provider takes a while.
                    LoadingGate(isLoading: jobs == nil && model.saving.failure == nil) { show in
                        if show == .placeholder {
                            SettingsSection(String(localized: "Models")) {
                                SettingsPlaceholderRows(count: Self.jobCount)
                            }
                        } else if let jobs {
                            models(jobs, title: title)
                        }
                    }
                }
            }
            .task(id: defaults.needsKey) { await model.review(defaults, title: title) }
            .sheet(item: $choosing) { job in
                JobModelSheet(job: job, selected: choices[job.job]?.id ?? job.model) { option in
                    if let option { choices[job.job] = option }
                    choosing = nil
                }
            }
        }

        /// A set's jobs, as its page lists them: chat, transcription, read aloud, images.
        private static let jobCount = 4

        /// The set's models and the action that makes it the default.
        @ViewBuilder private func models(_ jobs: [JobReview], title: String) -> some View {
            SettingsSection(String(localized: "Models"), footer: String(localized: "Summaries use the chat model.")) {
                ForEach(jobs) { row($0) }
            }
            SettingsSection(footer: footer(jobs)) {
                if defaults.inUse && choices.isEmpty {
                    SettingsRow(String(localized: "In Use"))
                } else {
                    SettingsAction(
                        defaults.needsDownload
                            ? String(localized: "Download and Use") : String(localized: "Use These Models"),
                        isBusy: model.applying == defaults.id
                    ) { Task { await model.apply(defaults, title: title, choices: picks) } }
                    .disabled(!hasChat(jobs))
                }
            }
        }

        private var picks: [JobChoice] {
            choices.map { JobChoice(job: $0.key, model: $0.value.id) }
        }

        private func hasChat(_ jobs: [JobReview]) -> Bool {
            choices[.chat] != nil || jobs.contains { $0.job == .chat && $0.model != nil }
        }

        /// A job's model; one the provider has others for opens the search to change it.
        private func row(_ job: JobReview) -> some View {
            let name = choices[job.job]?.name ?? job.name
            let gone = choices[job.job] == nil ? job.gone : nil
            return SettingsRow(
                DefaultSetWords.job(job.job),
                detail: gone.map { String(localized: "\($0) is no longer offered") }
            ) {
                if job.options.isEmpty {
                    SettingsValue(name ?? DefaultSetWords.none(job.job))
                } else {
                    Button(name ?? String(localized: "Choose…")) { choosing = job }
                }
            }
        }

        private func footer(_ jobs: [JobReview]) -> String? {
            if !hasChat(jobs) { return String(localized: "Choose a chat model to use this set.") }
            if defaults.needsDownload && !defaults.inUse {
                return String(localized: "The models download in the background.")
            }
            return String(localized: "Change any one later under Pick your own.")
        }
    }

    /// Search the provider's own models that can do a job, and pick one.
    private struct JobModelSheet: View {
        let job: JobReview
        let done: (JobOption?) -> Void
        @State private var query = ""
        @State private var selection: String?

        init(job: JobReview, selected: String?, done: @escaping (JobOption?) -> Void) {
            self.job = job
            self.done = done
            _selection = State(initialValue: selected)
        }

        var body: some View {
            FormSheet(
                String(localized: "Choose a \(DefaultSetWords.job(job.job)) Model"),
                action: String(localized: "Choose"),
                canSubmit: selection != nil, onCancel: { done(nil) },
                onSubmit: { done(job.options.first { $0.id == selection }) }
            ) {
                SearchList(
                    String(localized: "Search models"), query: $query, items: shown,
                    empty: String(localized: "No models found"), loading: String(localized: "Loading models…")
                ) { option in
                    Button {
                        selection = option.id
                    } label: {
                        Row(option.name, isSelected: selection == option.id)
                    }
                    .buttonStyle(.plain)
                }
            }
        }

        private var shown: [JobOption] {
            let typed = query.trimmingCharacters(in: .whitespaces)
            guard !typed.isEmpty else { return job.options }
            return job.options.filter {
                $0.name.localizedCaseInsensitiveContains(typed) || $0.id.localizedCaseInsensitiveContains(typed)
            }
        }
    }
#endif
