#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// What dictation has under way: models downloading, the open microphone, dictations waiting for the Mac.
    struct PhoneSpeechActivityView: View {
        let model: PhoneSpeechViewModel

        var body: some View {
            List {
                ForEach(model.models.filter { model.downloads[$0.id] != nil }) { speech in
                    let fraction = model.downloads[speech.id] ?? nil
                    GlyphRow(
                        speech.name, detail: PhoneSpeechCopy.downloaded(fraction, of: speech.bytes),
                        glyph: .progress(fraction)
                    ) { CancelDownloadButton(model: model, speech: speech) }
                }
                if let end = model.micEndsAt {
                    GlyphRow(
                        PhoneSpeechCopy.micOn, detail: PhoneSpeechCopy.micUntil(end), glyph: .symbol("mic.fill")
                    ) {
                        Button(PhoneSpeechCopy.turnOff, action: model.closeMicrophone).buttonStyle(.pill)
                    }
                }
                if !model.waiting.isEmpty {
                    GlyphRow(
                        PhoneSpeechCopy.waitingCount(model.waiting.count), detail: PhoneSpeechCopy.waitingNote,
                        glyph: .symbol("tray.and.arrow.up"))
                }
            }
            .groupedCards()
        }
    }

    /// Stops a model's download.
    struct CancelDownloadButton: View {
        let model: PhoneSpeechViewModel
        let speech: PhoneSpeechModel

        var body: some View {
            RoundButton(systemImage: "xmark", role: .quiet, help: PhoneSpeechCopy.cancelDownload(speech.name)) {
                Task { await model.cancelDownload(speech.id) }
            }
        }
    }

    /// The one mark for what is under way, the most pressing first: copper while something runs.
    struct PhoneActivityMark: View {
        let model: PhoneSpeechViewModel

        var body: some View {
            if model.micEndsAt != nil {
                Image(systemName: "mic.fill").foregroundStyle(Palette.accent)
            } else if !model.downloads.isEmpty {
                // Several at once: the one furthest from done.
                ActivityMark(
                    "arrow.down", tint: Palette.accent, fraction: model.downloads.values.compactMap(\.self).min() ?? 0)
            } else {
                Image(systemName: "tray.and.arrow.up")
            }
        }
    }

    extension PhoneSpeechViewModel {
        /// Something is under way, or waits for the Mac.
        var hasActivity: Bool { micEndsAt != nil || !downloads.isEmpty || !waiting.isEmpty }
    }

    #Preview("Dictation activity") {
        BottomSheet(PhoneSpeechCopy.activity) { PhoneSpeechActivityView(model: .sample()) }
    }
#endif
