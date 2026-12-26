#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// Starts a dictation in Roci.
    struct DictateButton: View {
        let model: PhoneSpeechViewModel

        var body: some View {
            RoundButton(
                systemImage: SessionSymbol.dictation, role: .copper, size: .bar, help: PhoneSpeechCopy.dictate
            ) {
                // Without a model there is nothing to hear with: setup comes first.
                if model.chosenModel == nil { model.showsSetup = true } else { Task { await model.start(.app) } }
            }
        }
    }

    extension View {
        /// The dictation under way and dictation's setup, over whatever the app shows: the keyboard can open either.
        public func dictates(with model: PhoneSpeechViewModel, appName: String) -> some View {
            modifier(PhoneRecorder(model: model, appName: appName))
        }
    }

    private struct PhoneRecorder: ViewModifier {
        @Bindable var model: PhoneSpeechViewModel
        let appName: String

        func body(content: Content) -> some View {
            content
                // While it listens, its bar has the way out.
                .bottomSheet(
                    PhoneSpeechCopy.title, height: .half, showsClose: model.take?.isRunning != true,
                    isPresented: isShown
                ) { RecorderView(model: model) }
                .bottomSheet(PhoneSpeechCopy.setUp, isPresented: setup) {
                    PhoneSpeechSetupView(model: model, appName: appName)
                }
                .alert(
                    model.failure ?? "",
                    isPresented: Binding(get: { model.failure != nil }, set: { if !$0 { model.failure = nil } })
                ) {}
        }

        private var isShown: Binding<Bool> {
            Binding(get: { model.showsTake }, set: { if !$0 { model.close() } })
        }

        /// Never over a dictation: one sheet at a time.
        private var setup: Binding<Bool> {
            Binding(get: { model.showsSetup && !model.showsTake }, set: { model.showsSetup = $0 })
        }
    }

    /// The dictation: its words as they come, the voice's line with Cancel and Done, then all of its words to copy.
    private struct RecorderView: View {
        let model: PhoneSpeechViewModel

        var body: some View {
            if let take = model.take {
                if let text = take.text {
                    WholeText(text)
                } else {
                    dictating(take).interactiveDismissDisabled(take.isRunning)
                }
            }
        }

        private func dictating(_ take: PhoneSpeechViewModel.Take) -> some View {
            VStack(spacing: Spacing.large) {
                if case .keyboard = take.origin, take.isRunning {
                    Text(PhoneSpeechCopy.goBack)
                        .font(Typography.callout)
                        .foregroundStyle(Palette.secondaryText)
                        .multilineTextAlignment(.center)
                }
                SpokenWords(
                    committed: take.committed, tentative: take.tentative, isOver: take.phase != .recording,
                    notice: notice(take)
                )
                .frame(maxHeight: .infinity, alignment: .top)
                if take.isRunning {
                    DictationBar(
                        phase: take.phase, levels: model.levels,
                        label: VoiceCopy.label(take.phase, ending: nil, failure: nil),
                        words: (SharedCopy.cancel, PhoneSpeechCopy.done), onCancel: model.close, onDone: model.finish)
                }
            }
            .padding(Spacing.large)
            .task { await model.followLevels() }
        }

        private func notice(_ take: PhoneSpeechViewModel.Take) -> SpokenWords.Notice? {
            if let failure = take.failure { return .failed(failure) }
            return VoiceCopy.notice(take.phase, liveLost: false, failure: nil)
        }
    }
#endif
