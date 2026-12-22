import Client
import SwiftUI
import UI

/// The composer's mic: a click dictates, a right click chooses the speech model it dictates with.
struct MicButton: View {
    let voice: VoiceViewModel
    let openSettings: (SettingsPane) -> Void
    let dictate: () -> Void

    var body: some View {
        Button(VoiceCopy.voice, systemImage: "mic", action: dictate)
            .labelStyle(.iconOnly)
            .buttonStyle(.chip)
            .help(tip)
            .contextMenu {
                SpeechModelItems(model: voice.speech, onDevice: voice.onDevice) {
                    Button {
                        openSettings(.defaultModels)
                    } label: {
                        MenuOption(String(localized: "Speech Settings…"), systemImage: "gearshape")
                    }
                }
                .systemIcons()
            }
            .task { await voice.loadSpeechModels() }
            // Providers and downloads change in Settings' own window: the menu is current by the time it opens.
            .onHover { if $0 { Task { await voice.loadSpeechModels() } } }
            .accessibilityIdentifier("chat.voice")
    }

    private var tip: String {
        guard let name = voice.speech.speechName else { return VoiceCopy.voice }
        return String(localized: "Dictate with \(name). Right-click to change the model.")
    }
}
