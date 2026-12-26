#if os(macOS)
    import Client
    import SwiftUI
    import UI

    /// One voice: play it, or press it to make it the voice that reads aloud.
    struct VoiceRow: View {
        let voice: Voice
        let engine: ReadAloudEngine
        /// The downloaded model that makes it, where voices of several are listed together.
        var model: String?
        let defaults: DefaultModelsViewModel
        let voices: VoicesViewModel

        var body: some View {
            let sample = VoicesViewModel.Sample(engine: engine, voice: voice.id)
            let isPlaying = voices.playing == sample
            SettingsChoiceRow(
                voice.name, detail: VoiceWords.detail(voice, model: model), failure: voices.sampleFailures[sample],
                isChosen: voices.findChosen(defaults.readAloud, in: engine) == voice.id, choose: choose
            ) {
                IconButton(
                    isPlaying ? "stop.fill" : "play.fill",
                    help: isPlaying ? String(localized: "Stop \(voice.name)") : String(localized: "Play \(voice.name)"),
                    tone: .accent
                ) { Task { await voices.play(sample) } }
            }
        }

        private func choose() {
            Task {
                await defaults.setReadAloud(engine, voice: voice.id)
                await voices.read(engine)
            }
        }
    }
#endif
