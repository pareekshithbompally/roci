import Client
import SwiftUI
import UI

/// Settings › General.
struct GeneralSettingsView: View {
    @Bindable var model: GeneralSettingsViewModel
    let header: PaneHeader
    @AppStorage(Appearance.storageKey) private var appearance = Appearance.system

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
            SettingsSection(
                String(localized: "Appearance"),
                footer: String(
                    localized:
                        "Tool Activity shows the tools used in each answer. Model icons load from huggingface.co.")
            ) {
                SettingsRow(String(localized: "Theme")) {
                    Picker("Theme", selection: $appearance) {
                        ForEach(Appearance.allCases) { Text($0.title).tag($0) }
                    }
                    .pickerStyle(.segmented)
                    .settingsMenu()
                }
                SettingsRow(String(localized: "Tool Activity")) {
                    Toggle("Show tool activity", isOn: .saving(model.showToolActivity, model.setShowToolActivity))
                        .settingsSwitch()
                }
                SettingsRow(String(localized: "Model Icons")) {
                    Toggle("Show model icons", isOn: .saving(model.showModelIcons, model.setShowModelIcons))
                        .settingsSwitch()
                }
            }
            SettingsSection(String(localized: "Capture"), footer: transcribeFooter) {
                SettingsRow(String(localized: "Input Source")) {
                    Picker("Input Source", selection: .saving(model.captureSource, model.setCaptureSource)) {
                        Text("System + Microphone").tag(CaptureSource.systemAndMicrophone)
                        Text("System Audio").tag(CaptureSource.system)
                        Text("Microphone").tag(CaptureSource.microphone)
                    }
                    .settingsMenu()
                }
                SettingsRow(String(localized: "Transcribe")) {
                    Picker("Transcribe", selection: .saving(model.transcribe, model.setTranscribe)) {
                        Text("While Recording").tag(GeneralSettingsViewModel.Transcribe.live)
                        Text("After Recording").tag(GeneralSettingsViewModel.Transcribe.after)
                        Text("Only When I Ask").tag(GeneralSettingsViewModel.Transcribe.manual)
                    }
                    .settingsMenu()
                }
            }
            SettingsSection(
                String(localized: "Imports"),
                footer: String(localized: "How many imported audio files are processed at the same time.")
            ) {
                SettingsRow(String(localized: "Audio Processing")) {
                    Picker("Audio Processing", selection: .saving(model.importsAtOnce, model.setImportsAtOnce)) {
                        Text("One at a time").tag(1)
                        ForEach(2...max(2, model.maxImportsAtOnce), id: \.self) {
                            Text("\($0) at once").tag($0)
                        }
                    }
                    .settingsMenu()
                }
            }
        }
        .task { await model.load() }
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
