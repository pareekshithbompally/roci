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
                    Section { Button(PhoneSpeechCopy.setUp) { model.showsSetup = true } }
                }
                Section(PhoneSpeechCopy.model) { SpeechModelRows(model: model) { deleting = $0 } }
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
            .groupedCards()
        }

        private func micMinutes(_ minutes: MicMinutes) -> Binding<Int> {
            Binding(get: { minutes.chosen }, set: { chosen in Task { await model.setMicMinutes(chosen) } })
        }
    }

    /// A model that must be told which languages are spoken: to use it, and its languages.
    private struct SpeechModelPage: View {
        let model: PhoneSpeechViewModel
        let id: String

        var body: some View {
            if let speech = model.models.first(where: { $0.id == id }) {
                Page(title: speech.name) {
                    Form {
                        Section {
                            Toggle(PhoneSpeechCopy.useModel, isOn: isChosen(speech)).disabled(speech.isChosen)
                        }
                        Section(PhoneSpeechCopy.languages) {
                            ForEach(speech.languages) { language in
                                Toggle(PersonalizationWords.language(language.code), isOn: spoken(language))
                            }
                        }
                    }
                    .tint(Palette.accent)
                    .groupedCards()
                }
                .navigationBarTitleDisplayMode(.inline)
            }
        }

        /// Another model takes its place; it is never just turned off.
        private func isChosen(_ speech: PhoneSpeechModel) -> Binding<Bool> {
            Binding(get: { speech.isChosen }, set: { on in if on { Task { await model.choose(speech) } } })
        }

        private func spoken(_ language: PhoneSpeechModel.Language) -> Binding<Bool> {
            Binding(get: { language.isSpoken }, set: { on in Task { await model.setSpoken(language, on) } })
        }
    }

    /// The speech models: Get one, tap one that is here to choose it or tell it your languages, swipe to delete it.
    struct SpeechModelRows: View {
        let model: PhoneSpeechViewModel
        /// Asks before deleting; nil where a model can't be deleted.
        var onDelete: ((PhoneSpeechModel) -> Void)?

        var body: some View {
            ForEach(model.models) { speech in
                SpeechModelRow(model: model, speech: speech)
                    .swipeActions {
                        if let onDelete, speech.state == .ready || speech.state == .partial {
                            SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete) { onDelete(speech) }
                        }
                    }
            }
        }
    }

    /// A speech model: whose it is, what it knows, how big it is, and where it stands.
    private struct SpeechModelRow: View {
        let model: PhoneSpeechViewModel
        let speech: PhoneSpeechModel

        var body: some View {
            if speech.state == .ready, speech.needsLanguages {
                NavigationLink {
                    SpeechModelPage(model: model, id: speech.id)
                } label: {
                    row
                }
            } else if speech.state == .ready, !speech.isChosen {
                Button {
                    Task { await model.choose(speech) }
                } label: {
                    row.contentShape(.rect)
                }
            } else {
                row
            }
        }

        private var isDownloading: Bool { model.downloads[speech.id] != nil }

        private var detail: String {
            guard isDownloading else { return PhoneSpeechCopy.facts(speech) }
            return PhoneSpeechCopy.downloaded(model.downloads[speech.id] ?? nil, of: speech.bytes)
        }

        private var row: some View {
            GlyphRow(speech.name, detail: detail, glyph: .logo(BrandLogo.maker(speech.maker))) { standing }
        }

        @ViewBuilder private var standing: some View {
            if isDownloading {
                CancelDownloadButton(model: model, speech: speech)
            } else if speech.state == .ready {
                if speech.isChosen { DoneMark(PhoneSpeechCopy.chosen) }
            } else {
                Button(speech.state == .partial ? PhoneSpeechCopy.resume : SharedCopy.get) {
                    Task { await model.download(speech.id) }
                }
                .buttonStyle(.pill)
            }
        }
    }

    #Preview("Dictation settings") {
        NavigationStack { PhoneSpeechSettingsView(model: .sample(), appName: "App") }
    }
#endif
