#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Everything dictating needs, each step as it stands now: a model, the microphone, the keyboard, Full Access.
    struct PhoneSpeechSetupView: View {
        let model: PhoneSpeechViewModel
        let appName: String
        @State private var tried = ""

        var body: some View {
            Form {
                if model.chosenModel == nil {
                    Section(PhoneSpeechCopy.model) { SpeechModelRows(model: model) }
                } else {
                    step(PhoneSpeechCopy.model, detail: model.chosenModel?.name, symbol: "waveform") { done }
                }
                SpeechLanguagesSection(model: model)
                step(PhoneSpeechCopy.microphone, symbol: "mic") {
                    PermissionAction(
                        microphone, onAsk: { Task { await model.askForMicrophone() } },
                        onOpenSettings: model.system.openSettings)
                }
                step(
                    PhoneSpeechCopy.addKeyboard, detail: PhoneSpeechCopy.addKeyboardNote(appName: appName),
                    symbol: "keyboard"
                ) { if model.isKeyboardAdded { done } else { settingsButton } }
                Section {
                    row(
                        PhoneSpeechCopy.fullAccess, detail: PhoneSpeechCopy.fullAccessNote(appName: appName),
                        symbol: "lock.open"
                    ) { if model.hasFullAccess { done } else { settingsButton } }
                    TextField(PhoneSpeechCopy.tryIt, text: $tried, axis: .vertical)
                }
            }
        }

        private var microphone: PermissionAction.State {
            switch model.microphone {
            case .notAsked: .askable
            case .allowed: .allowed
            case .refused: .deniedInSettings
            }
        }

        private var done: some View {
            Image(systemName: "checkmark").foregroundStyle(Palette.success).accessibilityLabel(PhoneSpeechCopy.ready)
        }

        private var settingsButton: some View {
            Button(PhoneSpeechCopy.openSettings, action: model.system.openSettings)
        }

        private func step(
            _ title: String, detail: String? = nil, symbol: String, @ViewBuilder standing: () -> some View
        ) -> some View {
            Section { row(title, detail: detail, symbol: symbol, standing: standing) }
        }

        private func row(
            _ title: String, detail: String? = nil, symbol: String, @ViewBuilder standing: () -> some View
        ) -> some View {
            GlyphRow(title, detail: detail, glyph: .symbol(symbol), accessory: standing)
        }
    }

    extension PhoneSpeechViewModel {
        /// Sample dictation for previews.
        static func sample() -> PhoneSpeechViewModel {
            let model = PhoneSpeechViewModel(system: SampleSystem(), link: nil) { MockPhoneSpeech() }
            Task { await model.follow() }
            return model
        }
    }

    /// An iPhone with the microphone allowed and no keyboard yet.
    private final class SampleSystem: PhoneSpeechSystem {
        let microphone = PhonePermission.allowed
        let isKeyboardAdded = false
        let isInFront = true
        func askForMicrophone() async -> Bool { true }
        func openSettings() {}
        func copy(_ text: String) {}
        func beginWork() {}
        func endWork() {}
        func show(_ activity: PhoneSpeechActivity?) {}
    }

    #Preview("Dictation setup") {
        BottomSheet(PhoneSpeechCopy.finishSetup) { PhoneSpeechSetupView(model: .sample(), appName: "App") }
    }
#endif
