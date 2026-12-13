import Client
import SwiftUI
import UI

/// Settings › Recording & Dictation: what Record captures and when it transcribes, the dictation overlay and the access
/// dictating into other apps needs, and how many imports run at once. Rust's general settings, shared with General.
struct RecordingSettingsView: View {
    @Bindable var model: GeneralSettingsViewModel
    let appName: String
    let system: any SystemServices
    let header: PaneHeader
    @AppStorage(OverlayPosition.storageKey) private var overlayPosition = OverlayPosition.top
    @State private var access: [SystemPermission: PermissionAction.State] = [:]
    @Environment(\.scenePhase) private var scenePhase

    /// What pasting into other apps needs; posting keys shows only where macOS asks for it apart (27.3 and later).
    private static let dictationPermissions: [SystemPermission] = [.accessibility, .postEvents]

    var body: some View {
        SettingsPage(header: header, failure: model.saving.failure, isLoading: !model.saving.isLoaded) {
            SettingsSection(String(localized: "Recording"), footer: recordingFooter) {
                SettingsRow(String(localized: "Input Source")) {
                    Picker("Input Source", selection: .saving(model.captureSource, model.setCaptureSource)) {
                        Text("System + Microphone").tag(CaptureSource.systemAndMicrophone)
                        Text("System Audio").tag(CaptureSource.system)
                        Text("Microphone").tag(CaptureSource.microphone)
                    }
                    .settingsMenu()
                }
                SettingsRow(String(localized: "Ask when nothing is heard for")) {
                    Picker(
                        "Ask when nothing is heard for",
                        selection: .saving(model.silenceCheckMinutes, model.setSilenceCheckMinutes)
                    ) {
                        ForEach(model.silenceCheckOptions, id: \.self) { minutes in
                            Text(silenceCheckTitle(minutes)).tag(minutes)
                        }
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
            SettingsSection(
                String(localized: "Dictation"),
                footer: String(
                    localized:
                        "\(appName) pastes your words where your cursor is. When it can’t, they stay on the clipboard and in Dictations. Drag the overlay to move it; it then stays where you leave it."
                )
            ) {
                SettingsRow(String(localized: "Overlay Position")) {
                    Picker("Overlay Position", selection: $overlayPosition) {
                        ForEach(OverlayPosition.allCases, id: \.self) { Text($0.title).tag($0) }
                    }
                    .settingsMenu()
                }
                ForEach(Self.dictationPermissions, id: \.self) { permission in
                    let state = access[permission] ?? .unknown
                    if state != .unknown {
                        SettingsRow(Self.title(permission)) {
                            PermissionAction(
                                state,
                                onAsk: { Task { await request(permission) } },
                                onOpenSettings: { system.openSettings(permission.settingsPane) })
                        }
                    }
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
        }
        .task {
            await model.load()
            await refresh()
        }
        // Coming back from System Settings shows what was turned on there.
        .onChange(of: scenePhase) { _, phase in
            if phase == .active { Task { await refresh() } }
        }
    }

    /// What the chosen source needs.
    private var captureFooter: String {
        switch model.captureSource {
        case .systemAndMicrophone: String(localized: "Screen Recording and Microphone access required.")
        case .system: String(localized: "Screen Recording permission required.")
        case .microphone: String(localized: "Microphone access required.")
        }
    }

    /// What the chosen source needs, then what the recording check does with no answer.
    private var recordingFooter: String {
        let answer = model.silenceAnswerMinutes
        return captureFooter + " "
            + String(localized: "With no answer in \(answer) minutes, the recording stops and is saved for later.")
    }

    /// A recording check choice: Off, or its minutes.
    private func silenceCheckTitle(_ minutes: Int?) -> String {
        guard let minutes else { return String(localized: "Off") }
        return minutes == 1 ? String(localized: "1 minute") : String(localized: "\(minutes) minutes")
    }

    private var transcribeFooter: String {
        switch model.transcribe {
        case .live:
            String(localized: "The transcript and notes build as you talk; Stop finishes them and writes the summary.")
        case .after: String(localized: "Stop transcribes the recording and writes the summary.")
        case .manual: String(localized: "Recordings are kept; transcribe one from its page when you want it.")
        }
    }

    private static func title(_ permission: SystemPermission) -> String {
        switch permission {
        case .postEvents: String(localized: "Paste into other apps")
        default: String(localized: "Accessibility")
        }
    }

    private func refresh() async {
        for permission in Self.dictationPermissions {
            access[permission] = await system.access(permission)
        }
    }

    private func request(_ permission: SystemPermission) async {
        access[permission] = await system.requestAccess(permission)
    }
}

#Preview(
    "Recording & Dictation", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)
) {
    RecordingSettingsView(
        model: GeneralSettingsViewModel(client: MockClient()), appName: "App", system: PreviewSystemServices(),
        header: SettingsPane.recording.header(appName: "App"))
}
