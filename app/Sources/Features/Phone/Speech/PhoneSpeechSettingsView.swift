#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Dictation: what is left to set up, the speech model, and the keyboard's microphone.
    struct PhoneSpeechSettingsView: View {
        @Bindable var model: PhoneSpeechViewModel
        let appName: String
        @State private var deleting: PhoneSpeechModel?

        var body: some View {
            Page(title: PhoneSpeechCopy.title) { form }
                .deleteConfirmation(
                    $deleting, title: { PhoneSpeechCopy.deleteModel($0.name) },
                    message: { _ in PhoneSpeechCopy.deleteModelNote }
                ) { speech in Task { await model.delete(speech) } }
        }

        private var form: some View {
            Form {
                if !model.isSetUp {
                    Section { Button(PhoneSpeechCopy.finishSetup) { model.showsSetup = true } }
                }
                Section {
                    SpeechModelRows(model: model) { deleting = $0 }
                } header: {
                    Text(PhoneSpeechCopy.model)
                } footer: {
                    Text(PhoneSpeechCopy.modelNote)
                }
                SpeechLanguagesSection(model: model)
                if let minutes = model.micMinutes {
                    Section {
                        Picker(PhoneSpeechCopy.keepMicOn, selection: micMinutes(minutes)) {
                            ForEach(minutes.choices, id: \.self) { Text(PhoneSpeechCopy.minutes($0)).tag($0) }
                        }
                    } header: {
                        Text(PhoneSpeechCopy.keyboard)
                    } footer: {
                        Text(PhoneSpeechCopy.keepMicOnNote(appName: appName))
                    }
                }
            }
        }

        private func micMinutes(_ minutes: MicMinutes) -> Binding<Int> {
            Binding(get: { minutes.chosen }, set: { chosen in Task { await model.setMicMinutes(chosen) } })
        }
    }

    /// The languages the chosen model must be told are spoken; nothing where it needs none.
    struct SpeechLanguagesSection: View {
        let model: PhoneSpeechViewModel

        var body: some View {
            if let chosen = model.models.first(where: \.isChosen), chosen.needsLanguages {
                Section(PhoneSpeechCopy.languages) {
                    ForEach(chosen.languages) { language in
                        Toggle(PersonalizationWords.language(language.code), isOn: spoken(language))
                            .tint(Palette.accent)
                    }
                }
            }
        }

        private func spoken(_ language: PhoneSpeechModel.Language) -> Binding<Bool> {
            Binding(get: { language.isSpoken }, set: { on in Task { await model.setSpoken(language, on) } })
        }
    }

    /// The speech models: Get one, choose one that is here, swipe to delete it.
    struct SpeechModelRows: View {
        let model: PhoneSpeechViewModel
        /// Asks before deleting; nil where a model can't be deleted.
        var onDelete: ((PhoneSpeechModel) -> Void)?

        var body: some View {
            ForEach(model.models) { speech in
                GlyphRow(
                    speech.name, detail: PhoneSpeechCopy.size(speech.bytes),
                    glyph: .logo(BrandLogo.maker(speech.maker))
                ) { standing(speech) }
                .swipeActions {
                    if let onDelete, speech.state == .ready || speech.state == .partial {
                        SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete) { onDelete(speech) }
                    }
                }
            }
        }

        @ViewBuilder private func standing(_ speech: PhoneSpeechModel) -> some View {
            if let fraction = model.downloads[speech.id] {
                DownloadProgress(name: speech.name, fraction: fraction) { await model.cancelDownload(speech.id) }
            } else if speech.state == .ready {
                CheckCircle(isOn: speech.isChosen, label: speech.name) { Task { await model.choose(speech) } }
            } else {
                Button(speech.state == .partial ? PhoneSpeechCopy.resume : PhoneSpeechCopy.get) {
                    Task { await model.download(speech.id) }
                }
                .buttonStyle(.bordered)
                .buttonBorderShape(.capsule)
            }
        }
    }

    #Preview("Dictation settings") {
        NavigationStack { PhoneSpeechSettingsView(model: .sample(), appName: "App") }
    }
#endif
