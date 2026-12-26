#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// What dictation has under way: the open microphone, models downloading, dictations waiting for the Mac.
    struct PhoneSpeechActivityView: View {
        let model: PhoneSpeechViewModel

        var body: some View {
            List {
                if let end = model.micEndsAt {
                    ActivityRow(
                        PhoneSpeechCopy.micOn, mark: .openMic,
                        actions: [
                            .init("stop.fill", help: PhoneSpeechCopy.turnOff, perform: model.closeMicrophone)
                        ]
                    ) { Text(PhoneSpeechCopy.micUntil(end)) }
                }
                ForEach(model.models.filter { model.downloads[$0.id] != nil }) { download($0) }
                if !model.waiting.isEmpty {
                    ActivityRow(PhoneSpeechCopy.waitingCount(model.waiting.count), mark: .waiting) {
                        Text(PhoneSpeechCopy.waitingNote)
                    }
                }
            }
            .listStyle(.plain)
            .overlay {
                if model.activityMark == nil { EmptyState(PhoneSpeechCopy.nothing, systemImage: "checkmark.circle") }
            }
        }

        private func download(_ speech: PhoneSpeechModel) -> some View {
            let fraction = model.downloads[speech.id] ?? nil
            return ActivityRow(
                speech.name, mark: .download, fraction: fraction,
                actions: [
                    .init("xmark", help: PhoneSpeechCopy.cancel) { Task { await model.cancelDownload(speech.id) } }
                ]
            ) { Text(ModelWords.downloading(fraction)) }
        }
    }

    extension PhoneSpeechViewModel {
        /// The one mark for what is under way, the most pressing first; nil when nothing is.
        var activityMark: ActivityMark? {
            if micEndsAt != nil { return .openMic }
            if !downloads.isEmpty { return .download }
            return waiting.isEmpty ? nil : .waiting
        }
    }

    extension ActivityMark {
        fileprivate static var openMic: Self { .init("mic.fill", tint: Palette.accent) }
        fileprivate static var download: Self { .init("arrow.down.circle", tint: Palette.accent, activity: .pulse) }
        fileprivate static var waiting: Self { .init("tray.and.arrow.up", tint: Palette.secondaryText) }
    }
#endif
