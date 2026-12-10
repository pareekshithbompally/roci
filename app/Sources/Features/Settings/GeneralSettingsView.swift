import Client
import SwiftUI
import UI

/// Settings › General.
struct GeneralSettingsView: View {
    @Bindable var model: GeneralSettingsViewModel
    /// Whether search's models are downloaded: Refine results needs the reranker.
    let onDevice: OnDeviceViewModel
    let header: PaneHeader
    @AppStorage(Appearance.storageKey) private var appearance = Appearance.system
    @AppStorage(MenuBarItem.storageKey) private var showsMenuBarItem = true

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
            SettingsSection(
                String(localized: "Appearance"),
                footer: String(
                    localized:
                        "Tool Activity shows the tools used in each answer. Model Icons shows a local model’s maker in model menus."
                )
            ) {
                SettingsRow(String(localized: "Theme")) {
                    SegmentedChoice(
                        String(localized: "Theme"), selection: $appearance,
                        options: Appearance.allCases.map { ($0, $0.title) })
                }
                SettingsRow(String(localized: "Menu Bar")) {
                    Toggle("Show in menu bar", isOn: $showsMenuBarItem).settingsSwitch()
                }
                SettingsRow(String(localized: "Model Icons")) {
                    Toggle("Show model icons", isOn: .saving(model.showModelIcons, model.setShowModelIcons))
                        .settingsSwitch()
                }
                SettingsRow(String(localized: "Tool Activity")) {
                    Toggle("Show tool activity", isOn: .saving(model.showToolActivity, model.setShowToolActivity))
                        .settingsSwitch()
                }
            }
            SettingsSection(
                String(localized: "Imports"),
                footer: String(localized: "How many imported audio files Roci processes at the same time.")
            ) {
                SettingsRow(String(localized: "Audio Processing")) {
                    Picker("Audio Processing", selection: .saving(model.importsAtOnce, model.setImportsAtOnce)) {
                        // 1 to Rust's most at once.
                        ForEach(1...max(1, model.maxImportsAtOnce), id: \.self) { count in
                            Text(
                                count == 1 ? String(localized: "One at a time") : String(localized: "\(count) at once")
                            )
                            .tag(count)
                        }
                    }
                    .settingsMenu()
                }
            }
            SettingsSection(
                String(localized: "Search"),
                footer: String(
                    localized:
                        "Runs one more model on each document search, so the passage that answers comes first more often; each search takes a second or two longer. Needs the search models from Default Models."
                )
            ) {
                SettingsRow(String(localized: "Refine results")) {
                    Toggle(
                        String(localized: "Refine results"), isOn: .saving(model.refineSearch, model.setRefineSearch)
                    )
                    .settingsSwitch()
                    .disabled(!onDevice.hasSearchModels)
                }
            }
            SettingsSection(String(localized: "Capture"), footer: captureFooter) {
                SettingsRow(String(localized: "Input Source")) {
                    Picker("Input Source", selection: .saving(model.captureSource, model.setCaptureSource)) {
                        Text("System + Microphone").tag(CaptureSource.systemAndMicrophone)
                        Text("System Audio").tag(CaptureSource.system)
                        Text("Microphone").tag(CaptureSource.microphone)
                    }
                    .settingsMenu()
                }
            }
            SettingsSection(String(localized: "Transcription"), footer: transcribeFooter) {
                SettingsRow(String(localized: "Transcribe")) {
                    Picker("Transcribe", selection: .saving(model.transcribe, model.setTranscribe)) {
                        Text("While Recording").tag(GeneralSettingsViewModel.Transcribe.live)
                        Text("After Recording").tag(GeneralSettingsViewModel.Transcribe.after)
                        Text("Only When I Ask").tag(GeneralSettingsViewModel.Transcribe.manual)
                    }
                    .settingsMenu()
                }
            }
            SettingsSection(String(localized: "Setup")) {
                SettingsRow(String(localized: "First-Run Setup")) {
                    Button(String(localized: "Run Setup Again")) { Task { await model.runSetupAgain() } }
                }
            }
        }
        .task { await model.load() }
    }

    /// What the chosen source needs.
    private var captureFooter: String {
        switch model.captureSource {
        case .systemAndMicrophone: String(localized: "Screen Recording and Microphone access required.")
        case .system: String(localized: "Screen Recording permission required.")
        case .microphone: String(localized: "Microphone access required.")
        }
    }

    private var transcribeFooter: String {
        switch model.transcribe {
        case .live:
            String(localized: "The transcript and notes build as you talk; Stop finishes them and writes the summary.")
        case .after: String(localized: "Stop transcribes the recording and writes the summary.")
        case .manual: String(localized: "Recordings are kept; transcribe one from its page when you want it.")
        }
    }
}
