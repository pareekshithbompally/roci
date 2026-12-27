#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Settings › Dictation: what the Mac does in Roci, this iPhone's own speech model, the vocabulary, and the keyboard.
    struct PhoneSpeechSettingsView: View {
        let phone: PhoneViewModel
        @State private var deleting: PhoneSpeechModel?

        private var model: PhoneSpeechViewModel { phone.speech }
        private var appName: String { phone.appName }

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
                Section(PhoneSpeechCopy.inRoci) {
                    GlyphRow(
                        PhoneSpeechCopy.usesMac, detail: phone.computerSpeechModel,
                        glyph: .symbol("desktopcomputer"))
                }
                SpeechModelSection(PhoneSpeechCopy.onThisPhone, model: model, note: PhoneSpeechCopy.onThisPhoneNote) {
                    deleting = $0
                }
                Section(PhoneSpeechCopy.words) {
                    NavigationLink {
                        PhoneVocabularyView(phone: phone)
                    } label: {
                        LabeledContent(
                            PhoneSpeechCopy.vocabulary,
                            value: phone.personalization.settings.vocabulary.count.formatted())
                    }
                }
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

    /// The speech models: Get one, tap one that is here for its page, swipe to delete it.
    struct SpeechModelSection: View {
        private let title: String
        private let model: PhoneSpeechViewModel
        private let note: String?
        private let onDelete: ((PhoneSpeechModel) -> Void)?

        /// `onDelete` asks before deleting; nil where a model can't be deleted.
        init(
            _ title: String, model: PhoneSpeechViewModel, note: String? = nil,
            onDelete: ((PhoneSpeechModel) -> Void)? = nil
        ) {
            self.title = title
            self.model = model
            self.note = note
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
                if let note { Text(note) }
            }
        }

        /// iOS keeps its own model.
        private func canDelete(_ speech: PhoneSpeechModel) -> Bool {
            !speech.isBuiltIn && (speech.state == .ready || speech.state == .partial)
        }
    }

    /// A speech model: whose it is, what it writes, and where it stands. Every one that is here opens its page.
    private struct SpeechModelRow: View {
        let model: PhoneSpeechViewModel
        let speech: PhoneSpeechModel

        var body: some View {
            if speech.state == .ready || speech.isBuiltIn {
                NavigationLink {
                    SpeechModelPage(model: model, id: speech.id)
                } label: {
                    row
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
                if speech.isChosen { DoneMark(PhoneSpeechCopy.inUse) }
            } else {
                Button(speech.state == .partial ? PhoneSpeechCopy.resume : SharedCopy.get) {
                    Task { await model.download(speech.id) }
                }
                .buttonStyle(.pill)
            }
        }
    }

    #Preview("Dictation settings") {
        NavigationStack { Form { SpeechModelSection("On This iPhone", model: .sample()) } }
    }
#endif
