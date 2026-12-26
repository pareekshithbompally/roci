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
                        PhoneSpeechCopy.micOn, detail: PhoneSpeechCopy.micUntil(end), glyph: .symbol("mic.fill"),
                        style: .line, tint: Palette.accent
                    ) {
                        Button(PhoneSpeechCopy.turnOff, action: model.closeMicrophone).buttonStyle(.pill)
                    }
                }
                if !model.waiting.isEmpty {
                    GlyphRow(
                        PhoneSpeechCopy.waitingCount(model.waiting.count), detail: PhoneSpeechCopy.waitingNote,
                        glyph: .symbol("tray.and.arrow.up"), style: .line)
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

    extension PhoneSpeechViewModel {
        /// The one mark for what is under way, the most pressing first; nil when nothing is.
        var activityMark: ActivityMark? {
            if micEndsAt != nil { return .init("mic.fill", tint: Palette.accent) }
            if !downloads.isEmpty {
                // Several at once: the one furthest from done.
                return .init(
                    "arrow.down", tint: Palette.accent, fraction: downloads.values.compactMap(\.self).min() ?? 0)
            }
            return waiting.isEmpty ? nil : .init("tray.and.arrow.up", tint: Palette.primaryText)
        }
    }

    #Preview("Dictation activity") {
        BottomSheet(PhoneSpeechCopy.activity) { PhoneSpeechActivityView(model: .sample()) }
    }
#endif
