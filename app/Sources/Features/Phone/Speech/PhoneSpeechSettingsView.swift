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
                SpeechModelSection(PhoneSpeechCopy.model, model: model, appName: appName) { deleting = $0 }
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
                        Section {
                            ForEach(speech.languages) { language in
                                Toggle(PersonalizationWords.language(language.code), isOn: spoken(language))
                            }
                        } header: {
                            Text(PhoneSpeechCopy.languages)
                        } footer: {
                            if let language = speech.builtInLanguage { Text(PhoneSpeechCopy.oneLanguage(language)) }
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
    struct SpeechModelSection: View {
        private let title: String
        private let model: PhoneSpeechViewModel
        private let appName: String
        private let onDelete: ((PhoneSpeechModel) -> Void)?

        /// `onDelete` asks before deleting; nil where a model can't be deleted.
        init(
            _ title: String, model: PhoneSpeechViewModel, appName: String,
            onDelete: ((PhoneSpeechModel) -> Void)? = nil
        ) {
            self.title = title
            self.model = model
            self.appName = appName
            self.onDelete = onDelete
        }

        var body: some View {
            Section {
                ForEach(model.models) { speech in
                    SpeechModelRow(model: model, speech: speech)
                        .swipeActions {
                            if let onDelete, canDelete(speech) {
                                SwipeButton(SharedCopy.delete, systemImage: "trash", look: .delete) { onDelete(speech) }
                            }
                        }
                }
            } header: {
                Text(title)
            } footer: {
                if let builtIn = model.models.first(where: \.isBuiltIn) {
                    Text(PhoneSpeechCopy.modelNote(builtIn.name, appName: appName))
                }
            }
        }

        /// iOS keeps its own model.
        private func canDelete(_ speech: PhoneSpeechModel) -> Bool {
            !speech.isBuiltIn && (speech.state == .ready || speech.state == .partial)
        }
    }

    /// A speech model: whose it is, what it knows, how big it is, and where it stands.
    private struct SpeechModelRow: View {
        let model: PhoneSpeechViewModel
        let speech: PhoneSpeechModel

        var body: some View {
            if speech.needsLanguages, speech.state == .ready || speech.isBuiltIn {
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
            guard isDownloading, !speech.isBuiltIn else { return PhoneSpeechCopy.facts(speech) }
            return PhoneSpeechCopy.downloaded(model.downloads[speech.id] ?? nil, of: speech.bytes)
        }

        private var row: some View {
            GlyphRow(speech.name, detail: detail, glyph: glyph) { standing }
        }

        private var glyph: Glyph { speech.isBuiltIn ? .symbol("waveform") : .logo(BrandLogo.maker(speech.maker)) }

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
