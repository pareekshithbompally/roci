import Client
import SwiftUI
import UI

/// Settings › Default Models: provider default sets, then each job's model under "Pick your own".
struct DefaultModelsSettingsView: View {
    @Bindable var model: DefaultModelsViewModel
    let onDevice: OnDeviceViewModel
    let header: PaneHeader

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
                Text("Pick your own").font(Typography.title3).padding(.horizontal, Spacing.xSmall)
            }
            SettingsSection(
                String(localized: "Conversation"), footer: String(localized: "The model new chats start with.")
            ) {
                SettingsRow(String(localized: "Chat")) {
                    Picker(String(localized: "Chat"), selection: .saving(model.chatModel, model.setChatModel)) {
                        Text("None").tag("")
                        ForEach(model.chatChoices, id: \.value) { Text($0.label).tag($0.value) }
                    }
                    .settingsMenu()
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
                    Picker(String(localized: "Image generation"), selection: .saving(model.image, model.setImage)) {
                        Text("Off").tag(ModelRef?.none)
                        ForEach(model.imageChoices, id: \.value) { choice in
                            Text(choice.label)
                                .tag(ModelRef?.some(.init(provider: choice.provider, model: choice.modelId)))
                        }
                    }
                    .settingsMenu()
                }
            }
            meetingsSection
        }
        .navigationDestination(for: DefaultSetRoute.self) { route in
            if let set = model.sets.first(where: { $0.id == route.id }) { DefaultSetView(model: model, defaults: set) }
        }
        .task { await model.load() }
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
                Picker(String(localized: "Transcription"), selection: .saving(model.speech, model.setSpeech)) {
                    Text("None").tag(ModelRef?.none)
                    ForEach(model.speechChoices, id: \.self) { option in
                        Text(option.label + (option.live ? " · " + String(localized: "Live") : ""))
                            .tag(ModelRef?.some(.init(provider: option.provider, model: option.model)))
                    }
                }
                .settingsMenu()
            }
            SettingsRow(String(localized: "Speech")) {
                Picker(
                    String(localized: "Speech"),
                    selection: .saving(model.readAloudEngine, model.setReadAloudEngine)
                ) {
                    Text("macOS voices").tag(ReadAloudEngine.systemVoices)
                    ForEach(model.speakChoices, id: \.value) { Text($0.label).tag(ReadAloudEngine.model(id: $0.value)) }
                }
                .settingsMenu()
            }
            SettingsRow(String(localized: "Voice")) {
                Button {
                    Task { await model.playSample() }
                } label: {
                    Image(systemName: model.playing ? "stop.fill" : "play.fill")
                }
                .help(model.playing ? String(localized: "Stop the sample") : String(localized: "Play a sample"))
                .accessibilityLabel(
                    model.playing ? String(localized: "Stop the sample") : String(localized: "Play a sample"))
                Picker(String(localized: "Voice"), selection: .saving(model.voice, model.setVoice)) {
                    ForEach(model.voices) { voice in
                        Text([voice.name, voice.detail].compactMap(\.self).joined(separator: " · "))
                            .tag(String?.some(voice.id))
                    }
                }
                .settingsMenu()
                .disabled(model.voices.isEmpty)
            }
        }
    }

    private var meetingsSection: some View {
        SettingsSection(
            String(localized: "Meetings"),
            footer: String(
                localized:
                    "Writes each meeting’s overview, decisions and action items. Meeting search finds meetings and chats by meaning, on this device."
            )
        ) {
            SettingsRow(String(localized: "Summaries")) {
                Picker(String(localized: "Summaries"), selection: .saving(model.summaryModel, model.setSummaryModel)) {
                    Text("Same as Chat").tag("")
                    ForEach(model.chatChoices, id: \.value) { Text($0.label).tag($0.value) }
                }
                .settingsMenu()
            }
            if let embedding = onDevice.models("embedding").first {
                SettingsRow(String(localized: "Search")) {
                    if embedding.installed {
                        SettingsValue(embedding.name)
                    } else if let progress = onDevice.progress[embedding.id] {
                        Text(progress.map { "\(Int($0 * 100))%" } ?? String(localized: "Preparing…"))
                            .font(Typography.monospacedDigits)
                            .foregroundStyle(Palette.secondaryText)
                        IconButton("stop.circle", help: String(localized: "Cancel download")) {
                            Task { await onDevice.cancel(embedding.id) }
                        }
                    } else {
                        IconButton(
                            "arrow.down.circle", help: String(localized: "Download \(embedding.name)"), tone: .accent
                        ) { Task { await onDevice.download(embedding.id) } }
                    }
                }
            }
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
