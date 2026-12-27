#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Everything dictating needs: a model, the microphone, the keyboard, then a place to try it. Rows change, never move.
    struct PhoneSpeechSetupView: View {
        let model: PhoneSpeechViewModel
        let appName: String
        @State private var tried = ""

        var body: some View {
            Form {
                SpeechModelSection(PhoneSpeechCopy.chooseModel, model: model, note: modelNote)
                Section(PhoneSpeechCopy.turnOn) {
                    microphone
                    keyboard
                }
                Section(PhoneSpeechCopy.tryKeyboard) {
                    TextField(PhoneSpeechCopy.tryIt(appName: appName), text: $tried, axis: .vertical)
                        .disabled(model.chosenModel == nil || !model.isKeyboardAdded)
                }
            }
            .groupedCards()
        }

        /// Which models the keyboard can run by itself.
        private var modelNote: String? {
            model.models.first(where: \.isBuiltIn).map { PhoneSpeechCopy.modelNote($0.name, appName: appName) }
        }

        private var microphone: some View {
            GlyphRow(PhoneSpeechCopy.microphone, glyph: .symbol("mic")) {
                PermissionAction(
                    permission, onAsk: { Task { await model.askForMicrophone() } },
                    onOpenSettings: model.system.openSettings)
            }
        }

        /// The keyboard and its Full Access are turned on in the same place, so they are one step.
        private var keyboard: some View {
            GlyphRow(
                PhoneSpeechCopy.keyboard, detail: PhoneSpeechCopy.keyboardNote(appName: appName),
                glyph: .symbol("keyboard")
            ) {
                if model.isKeyboardAdded, model.hasFullAccess {
                    DoneMark(PhoneSpeechCopy.ready)
                } else {
                    Button(SharedCopy.open, action: model.system.openSettings).buttonStyle(.pill)
                }
            }
        }

        private var permission: PermissionAction.State {
            switch model.microphone {
            case .notAsked: .askable
            case .allowed: .allowed
            case .refused: .deniedInSettings
            }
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
        BottomSheet(PhoneSpeechCopy.setUp) { PhoneSpeechSetupView(model: .sample(), appName: "App") }
    }
#endif
