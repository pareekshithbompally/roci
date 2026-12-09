import Client
import SwiftUI
import UI

/// Settings › Default Models: provider default sets, then each job's model under "Pick your own".
struct DefaultModelsSettingsView: View {
    @Bindable var model: DefaultModelsViewModel
    let onDevice: OnDeviceViewModel
    let header: PaneHeader
    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
            if !model.sets.isEmpty {
                SettingsSection(
                    String(localized: "Provider defaults"),
                    footer: String(localized: "Each sets every job below in one step. Add providers in Providers.")
                ) {
                    ForEach(model.sets) { set in
                        SettingsLink(
                            DefaultSetWords.title(set), glyph: .logo(BrandLogo.provider(set.provider)),
                            value: DefaultSetRoute(id: set.id)
                        ) {
                            if set.inUse { SettingsValue(String(localized: "In Use")) }
                        }
                    }
                }
                Text("Pick your own").font(Typography.heading).padding(.horizontal, Spacing.xSmall)
            }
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
                    localized: "Once a reply is done, the chat’s own model names a new chat and suggests follow-ups.")
            ) {
                SettingsRow(String(localized: "Name chats automatically")) {
                    Toggle(String(localized: "Name chats automatically"), isOn: .saving(model.titles, model.setTitles))
                        .settingsSwitch()
                }
                SettingsRow(String(localized: "Suggest follow-ups")) {
                    Toggle(String(localized: "Suggest follow-ups"), isOn: .saving(model.followUps, model.setFollowUps))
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
                        model.image.map { model.imageChoices.choice($0)?.label ?? $0.model } ?? String(localized: "Off")
                    ModelMenu(
                        title: String(localized: "Image generation"), value: name,
                        selection: model.image, leading: [(nil, String(localized: "Off"))],
                        groups: model.imageChoices.menuGroups(ref),
                        choose: model.setImage
                    ) {
                        Text(name)
                    }
                    .settingsMenu()
                }
            }
            meetingsSection
            searchSection
        }
        .navigationDestination(for: DefaultSetRoute.self) { route in
            if let set = model.sets.first(where: { $0.id == route.id }) { DefaultSetView(model: model, defaults: set) }
        }
        .task { await model.load() }
        .onChange(of: onDevice.models) { Task { await model.reloadSpeech() } }
        // Access granted in System Settings shows on return.
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await model.reloadSpeech() } }
        }
    }

    private var speechSection: some View {
        SettingsSection(
            String(localized: "Speech"),
            footer: String(
                localized:
                    "Speech-to-text for transcripts, imports and dictation. Read aloud speaks replies; play a sample to hear a voice."
            )
        ) {
            SettingsRow(String(localized: "Transcription")) {
                let ref: (SpeechModelOption) -> ModelRef? = { .init(provider: $0.provider, model: $0.model) }
                let name =
                    model.speech.map { speech in
                        model.speechChoices.first { $0.provider == speech.provider && $0.model == speech.model }?
                            .label ?? speech.model
                    } ?? String(localized: "None")
                ModelMenu(
                    title: String(localized: "Transcription"), value: name,
                    selection: model.speech, leading: [(nil, String(localized: "None"))],
                    groups: model.speechChoices.menuGroups(ref),
                    progress: onDevice.progress, choose: model.setSpeech, setUp: setUpSpeech
                ) {
                    Text(name)
                }
                .settingsMenu()
            }
            SettingsRow(String(localized: "Speech")) {
                let engine: (ModelChoice) -> ReadAloudEngine = { .model(id: $0.value) }
                let name: String =
                    if case .model(let id) = model.readAloudEngine {
                        model.speakChoices.choice(id)?.label ?? id
                    } else {
                        String(localized: "macOS voices")
                    }
                ModelMenu(
                    title: String(localized: "Speech"), value: name,
                    selection: model.readAloudEngine, leading: [(.systemVoices, String(localized: "macOS voices"))],
                    groups: model.speakChoices.menuGroups(engine),
                    choose: model.setReadAloudEngine
                ) {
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

    /// Search's models as one item (the embedding model and the reranker download together, named in the footer), and
    /// Refine results, which runs the reranker on each document search once both are here.
    @ViewBuilder private var searchSection: some View {
        let models = onDevice.models(.embedding, .reranker)
        if !models.isEmpty {
            let names = models.map(\.name).formatted(.list(type: .and))
            let ready = models.allSatisfy(\.installed)
            SettingsSection(
                String(localized: "Search"),
                footer: String(
                    localized: "\(names), on this device: one finds passages by meaning, the other orders them.")
            ) {
                SettingsRow(String(localized: "Search models")) {
                    if ready {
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
            SettingsSection(
                footer: String(
                    localized:
                        "Runs one more model on each document search, so the passage that answers comes first more often; each search takes a second or two longer."
                )
            ) {
                SettingsRow(String(localized: "Refine results")) {
                    Toggle(
                        String(localized: "Refine results"), isOn: .saving(model.refineSearch, model.setRefineSearch)
                    )
                    .settingsSwitch()
                    .disabled(!ready)
                }
            }
        }
    }
}

extension DefaultModelsSettingsView {
    /// A chat model menu (Chat, Summaries): `none` first, saved as "".
    fileprivate func chatMenu(
        _ title: String, _ value: String, none: String, choose: @escaping @MainActor (String) async -> Void
    ) -> some View {
        let name = value.isEmpty ? none : model.chatChoices.choice(value)?.label ?? value
        return ModelMenu(
            title: title, value: name, selection: value, leading: [("", none)],
            groups: model.chatChoices.menuGroups(\.value),
            choose: choose
        ) {
            Text(name)
        }
        .settingsMenu()
    }

    /// Runs a speech model's step (its download, or Speech Recognition access); the model is chosen once it's ready.
    fileprivate func setUpSpeech(_ step: SetupStep, _ choice: ModelRef?) async {
        model.choose(onceReady: choice)
        switch step {
        case .download(let id, _):
            if let failure = await onDevice.download(id) { model.saving.report(failure) }
        case .allowSpeechRecognition: await model.allowSpeechRecognition()
        default: break
        }
    }
}

/// A provider default set's page, by its id.
struct DefaultSetRoute: Hashable {
    let id: String
}

/// The words of a default set (Rust sends the facts).
enum DefaultSetWords {
    static func title(_ set: DefaultSetRow) -> String {
        switch set.set {
        case .western: String(localized: "On this Mac · Western")
        case .indic: String(localized: "On this Mac · Indic")
        case nil: set.title
        }
    }
}

/// A set's page: what it holds per job, and the action that makes it the default.
struct DefaultSetView: View {
    let model: DefaultModelsViewModel
    let defaults: DefaultSetRow

    var body: some View {
        let title = DefaultSetWords.title(defaults)
        SettingsPage(title, failure: model.saving.failure) {
            SettingsSection(String(localized: "Defaults"), footer: footer) {
                row(String(localized: "Chat"), defaults.chat, none: String(localized: "Not set up"))
                row(String(localized: "Summaries"), defaults.chat, none: String(localized: "Not set up"))
                row(String(localized: "Transcription"), defaults.transcription, none: String(localized: "Not set up"))
                row(String(localized: "Speech"), defaults.readAloud, none: String(localized: "macOS voices"))
                row(String(localized: "Image generation"), defaults.images, none: String(localized: "Off"))
            }
            SettingsSection(
                footer: defaults.needsDownload && !defaults.inUse
                    ? String(localized: "The models download in the background.") : nil
            ) {
                if defaults.inUse {
                    SettingsRow(String(localized: "In Use"))
                } else {
                    SettingsAction(
                        defaults.needsDownload
                            ? String(localized: "Download and Use") : String(localized: "Use \(title) Defaults"),
                        isBusy: model.applying == defaults.id
                    ) { Task { await model.apply(defaults, title: title) } }
                    .disabled(defaults.chat == nil)
                }
            }
        }
    }

    private var footer: String {
        defaults.chat == nil
            ? String(localized: "No default available: no chat model Roci can start with was found.")
            : String(localized: "Change any one later under Pick your own.")
    }

    private func row(_ title: String, _ value: String?, none: String) -> some View {
        SettingsRow(title) { SettingsValue(value ?? none) }
    }
}
