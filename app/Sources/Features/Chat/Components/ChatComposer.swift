import Client
import QuickLook
import QuickLookThumbnailing
import SwiftUI
import UI
import UniformTypeIdentifiers

/// The message box: + on the left; the model, mic and Send/Stop on the right (the model as its logo when compact).
struct ChatComposer: View {
    @Bindable var model: ChatViewModel
    @FocusState.Binding var focused: Bool
    let recorder: RecorderState
    let onRecord: () -> Void
    let openSettings: (SettingsPane) -> Void
    /// Which side of the box the "@" and "/" completions float on: below a centred box, above one at the bottom.
    let completionsEdge: VerticalEdge
    /// Dictation, where the window offers it; the mic shows only then.
    var voice: VoiceViewModel?
    /// What the open file picker is for.
    @State private var filePick: FilePick?
    @State private var isPickingFile = false
    /// The file Quick Look shows.
    @State private var preview: URL?
    /// Each attached file's thumbnail, made once by Quick Look, by path.
    @State private var thumbnails: [String: Image] = [:]
    @State private var isDropTarget = false
    /// The pill as drawn: follows `voiceUp` inside the animation whose completion says the pill has gone.
    @State private var pillShown = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.widthClass) private var widthClass

    /// The pill is up in this chat's composer (only the chat that started the dictation shows it).
    private var voiceUp: Bool { voice?.isShowing(in: model) == true }

    /// The box never unmounts: while dictating it fades flat and the pill rises over it, the two crossing over on
    /// `Motion.Voice.soft…` (the pill in on `softIn` and out on `softOut`, the box out on `softOut` and in on `softIn`).
    /// Hidden, it takes no keys: it loses the caret and can't get it back until the pill has gone. Once the pill's
    /// removal completes, the caret comes back and a waiting Send goes out.
    var body: some View {
        box
            .animation(
                Motion.Voice.animation(
                    voiceUp ? Motion.Voice.softOut : Motion.Voice.softIn, reduceMotion: reduceMotion)
            ) {
                $0.opacity(voiceUp ? Motion.Voice.faded.opacity : Motion.Voice.settled.opacity)
            }
            .allowsHitTesting(!voiceUp)
            .accessibilityHidden(voiceUp)
            .overlay(alignment: .bottom) {
                if let voice, pillShown {
                    pill(voice)
                        // Narrow, past the composer's margins to the panel's own edges.
                        .padding(.horizontal, widthClass == .compact ? -widthClass.gutter : .zero)
                        .transition(VoicePill.transition(exit: voice.exit, reduceMotion: reduceMotion))
                }
            }
            .onChange(of: voiceUp, initial: true) { was, up in
                if up { focused = false }
                withAnimation(
                    Motion.Voice.animation(up ? Motion.Voice.softIn : Motion.Voice.softOut, reduceMotion: reduceMotion),
                    completionCriteria: .removed
                ) {
                    pillShown = up
                } completion: {
                    // Only a removal that finished with the pill still gone (it can come back up mid-exit).
                    guard was, !up, !pillShown else { return }
                    focused = true
                    voice?.pillGone()
                }
            }
            .onChange(of: focused) { _, now in
                if now, voiceUp { focused = false }
            }
    }

    private var box: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !model.attachments.isEmpty || !model.mentions.isEmpty {
                attachments
                    .padding(.horizontal, Spacing.medium)
                    .padding(.top, Spacing.medium)
            }
            TextField(model.placeholder, text: $model.draft, axis: .vertical)
                .textFieldStyle(.plain)
                .font(Typography.prose)
                .lineSpacing(Typography.proseLineSpacing)
                .lineLimit(1...Layout.composerMaxLines)
                .pointerStyle(.horizontalText)
                .frame(minHeight: Layout.composerMinText, alignment: .topLeading)
                .padding(.horizontal, Spacing.medium)
                .padding(.top, Spacing.medium)
                .padding(.bottom, Spacing.xSmall)
                .focused($focused)
                .onKeyPress(.return, phases: .down) { press in
                    guard !press.modifiers.contains(.shift) else { return .ignored }
                    if let completion = model.selectedCompletion {
                        model.choose(completion)
                    } else if !voiceUp {
                        model.send()
                    }
                    return .handled
                }
                .onKeyPress(.upArrow) { moveCompletion(by: -1) }
                .onKeyPress(.downArrow) { moveCompletion(by: 1) }
                .onKeyPress(.escape) {
                    guard model.completionsShown else { return .ignored }
                    model.dismissCompletions()
                    return .handled
                }
                .accessibilityIdentifier("chat.composer")
            HStack(spacing: Spacing.hairline) {
                addMenu
                Spacer()
                ModelPicker(model: model)
                if let usage = model.composer.usage, usage.level != .normal {
                    ContextRing(usage: usage, toolTokens: model.composer.tools?.tokensEachMessage)
                }
                if let dictate {
                    Button(VoiceCopy.voice, systemImage: "mic", action: dictate)
                        .labelStyle(.iconOnly)
                        .buttonStyle(.chip)
                        .help(VoiceCopy.voice)
                        .accessibilityIdentifier("chat.voice")
                }
                trailing
            }
            .padding(.horizontal, Spacing.small)
            .padding(.bottom, Spacing.small)
        }
        .floatingSurface(cornerRadius: Radius.composer, highlighted: isDropTarget)
        .overlay(alignment: completionsEdge == .top ? .top : .bottom) { completions }
        .contentShape(.rect)
        // The arrow everywhere but the words: without it the text field's I-beam stays once the pointer has left it.
        .pointerStyle(.default)
        .onTapGesture { focused = true }
        .fileImporter(
            isPresented: $isPickingFile, allowedContentTypes: filePick?.types(model.composer.attach) ?? [.item],
            allowsMultipleSelection: filePick?.isAttach ?? false
        ) { result in
            guard case .success(let urls) = result, let pick = filePick else { return }
            switch pick {
            case .attach: model.attach(urls)
            case .importMeeting(let transcript):
                if let url = urls.first { Task { await model.importMeeting(url, transcript: transcript) } }
            }
        }
        .quickLookPreview($preview)
        .dropDestination(for: URL.self) { urls, _ in
            model.attach(urls)
            return !urls.isEmpty
        } isTargeted: {
            isDropTarget = $0
        }
    }

    /// The pill, on the page's ground so a conversation behind it never shows through its words; Esc cancels.
    private func pill(_ voice: VoiceViewModel) -> some View {
        TimelineView(.periodic(from: voice.startedAt ?? .now, by: Motion.clockTick)) { context in
            VoicePill(
                phase: voice.phase, levels: voice.levels, committed: voice.committed, tentative: voice.tentative,
                liveLost: voice.liveLost, elapsed: voice.elapsed(at: context.date), label: voice.label,
                model: voice.model.map(ModelBadge.init),
                words: VoiceCopy.words(failure: voice.failureReason), onCancel: voice.cancel,
                onStop: { voice.stop(.box) },
                onSend: model.isStreaming ? nil : { voice.stop(.send) })
        }
        .fixedSize(horizontal: false, vertical: true)
        .background(Palette.page)
        .background {
            Button(action: voice.cancel) { EmptyView() }
                .buttonStyle(.plain)
                .keyboardShortcut(.cancelAction)
                .accessibilityHidden(true)
        }
    }

    /// The next message's meetings and files, each a chip whose menu previews it, sets how a document goes, or removes it.
    private var attachments: some View {
        ScrollView(.horizontal) {
            HStack(spacing: Spacing.small) {
                ForEach(model.mentions) { meeting in
                    ContextChip(meeting.title, systemImage: SessionSymbol.meeting) { model.removeMention(meeting) }
                }
                ForEach(model.attachments, id: \.path) { attachment in
                    Menu {
                        Button(String(localized: "Quick Look")) { preview = model.fileURL(of: attachment) }
                        if let options = model.composer.attach, options.canLookUp,
                            options.isDocument(attachment.filename)
                        {
                            Picker(
                                String(localized: "How It’s Sent"),
                                selection: Binding(
                                    get: { attachment.sendWhole }, set: { model.setSendWhole(attachment, $0) })
                            ) {
                                Text(String(localized: "Search")).tag(false)
                                Text(String(localized: "Send Whole")).tag(true)
                            }
                            .pickerStyle(.inline)
                        }
                        Divider()
                        Button(String(localized: "Remove"), role: .destructive) { model.removeAttachment(attachment) }
                    } label: {
                        ContextChip(
                            attachment.filename,
                            systemImage: SessionSymbol.of(mediaType: attachment.mediaType),
                            thumbnail: thumbnails[attachment.path])
                    }
                    .menuStyle(.button)
                    .buttonStyle(.plain)
                    .menuIndicator(.hidden)
                    .fixedSize()
                }
            }
        }
        .scrollIndicators(.never)
        .task(id: model.attachments.map(\.path)) { await makeThumbnails() }
    }

    /// Thumbnails for the files that have none yet, drawn by Quick Look off the main thread.
    private func makeThumbnails() async {
        let scale = NSScreen.main?.backingScaleFactor ?? 2
        for attachment in model.attachments where thumbnails[attachment.path] == nil {
            let request = QLThumbnailGenerator.Request(
                fileAt: model.fileURL(of: attachment), size: CGSize(width: IconSize.small, height: IconSize.small),
                scale: scale, representationTypes: .thumbnail)
            if let made = try? await QLThumbnailGenerator.shared.generateBestRepresentation(for: request) {
                thumbnails[attachment.path] = Image(nsImage: made.nsImage)
            }
        }
    }

    /// The completions, floating off the box's edge so the box never moves; one crossfade as they open or close.
    private var completions: some View {
        ZStack {
            if model.completionsShown {
                ComposerCompletions(model: model).transition(.opacity)
            }
        }
        .alignmentGuide(completionsEdge == .top ? .top : .bottom) { size in
            completionsEdge == .top ? size[.bottom] + Spacing.small : size[.top] - Spacing.small
        }
        .motion(Motion.standard, value: model.completionsShown)
    }

    private func moveCompletion(by step: Int) -> KeyPress.Result {
        guard model.completionsShown else { return .ignored }
        model.moveCompletion(by: step)
        return .handled
    }

    private func openPicker(_ pick: FilePick) {
        filePick = pick
        isPickingFile = true
    }

    private func attachScreenshot(_ window: ScreenCapture.Window?) {
        Task { await model.attachScreenshot(window) }
    }

    /// The + menu; the compact panel leaves meetings to the wide chat.
    private var addMenu: some View {
        let regular = widthClass == .regular
        return AddMenu(
            options: model.composer.attach, upload: { openPicker(.attach) }, screenshot: attachScreenshot,
            importMeeting: regular ? { openPicker(.importMeeting(transcript: $0)) } : nil,
            record: regular ? (recorder.meetingId != nil, onRecord) : nil,
            tools: ToolsMenu(composer: model.composer, openSettings: openSettings))
    }

    /// Starts dictation into this chat; nil where the window offers none or while a reply streams.
    private var dictate: (() -> Void)? {
        guard let voice, !model.isStreaming else { return nil }
        return { Task { await voice.start(into: model) } }
    }

    /// One round button: Stop while a reply streams, else Send, greyed until there is something to send.
    private var trailing: some View {
        let streaming = model.isStreaming
        return RoundButton(
            systemImage: streaming ? "stop.fill" : "arrow.up", role: streaming ? .secondary : .primary,
            help: streaming ? String(localized: "Stop") : String(localized: "Send"),
            action: streaming ? model.stopReply : model.send
        )
        .keyboardShortcut(streaming ? KeyboardShortcut(".", modifiers: .command) : nil)
        .disabled(!streaming && !model.canSend)
        .accessibilityIdentifier(streaming ? "chat.stop" : "chat.send")
    }
}

/// What a file picker is open for: files to attach, of any kind the model takes, or a recording or transcript to import.
private enum FilePick {
    case attach
    case importMeeting(transcript: Bool)

    var isAttach: Bool {
        if case .attach = self { true } else { false }
    }

    /// The file types the picker takes, from Rust's extensions.
    func types(_ options: AttachOptions?) -> [UTType] {
        let extensions =
            switch self {
            case .attach: options?.items.flatMap(\.extensions) ?? []
            case .importMeeting(transcript: false): options?.importAudio ?? []
            case .importMeeting(transcript: true): options?.importTranscript ?? []
            }
        return extensions.compactMap { UTType(filenameExtension: $0) }
    }
}
