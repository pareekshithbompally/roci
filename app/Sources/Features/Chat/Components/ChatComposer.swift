import Client
import QuickLook
import SwiftUI
import UI
import UniformTypeIdentifiers

/// The message box: + on the left; the model, mic and Send/Stop on the right.
struct ChatComposer: View {
    @Bindable var model: ChatViewModel
    @Binding var focused: Bool
    let recorder: RecorderState
    let onRecord: () -> Void
    let openSettings: (SettingsPane) -> Void
    /// Which side of the box what "@" offers floats on: below a centred box, above one at the bottom.
    let pickerEdge: VerticalEdge
    /// The chat's whole height: what "@" offers stays inside it.
    let pageHeight: CGFloat
    /// Dictation, where the window offers it; the mic shows only then.
    var voice: VoiceViewModel?
    /// What the open file picker is for.
    @State private var filePick: FilePick?
    @State private var isPickingFile = false
    /// The file Quick Look shows.
    @State private var preview: URL?
    @State private var editor = TokenEditor()
    /// The box and what "@" offers: a click anywhere else closes the list.
    @State private var clickArea = ClickArea()
    @Environment(\.openDestination) private var openDestination
    @State private var isDropTarget = false
    @State private var boxHeight: CGFloat = 0
    /// The pill as drawn: follows `voiceUp` inside the animation whose completion says the pill has gone.
    @State private var pillShown = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// The pill is up in this chat's composer (only the chat that started the dictation shows it).
    private var voiceUp: Bool { voice?.isShowing(in: model) == true }

    /// The box never unmounts: while dictating it fades and takes no keys, and the pill rises over it.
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
            .onChange(of: voice?.speech.saving.failure) { _, failure in
                if let failure { model.show(failure: failure) }
            }
            .onChange(of: focused) { _, now in
                if now, voiceUp { focused = false }
                if !now { model.picker.close() }
            }
            .onDisappear { model.picker.close() }
    }

    private var box: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !model.attachments.isEmpty || !model.attached.isEmpty {
                ComposerChips(model: model, fileMenu: menu(ofFile:name:remove:))
                    .padding(.horizontal, Spacing.medium)
                    .padding(.top, Spacing.medium)
            }
            TokenField(
                model.placeholder, text: $model.draft, word: Bindable(model.picker).word, isFocused: $focused,
                editor: editor, catchesTyping: !voiceUp, onClick: model.picker.reopen, onKey: take
            ) { token, remove in
                ShownReference(token).map { menu(of: $0, remove: remove) } ?? []
            }
            .frame(minHeight: Layout.composerMinText, alignment: .topLeading)
            .padding(.horizontal, Spacing.medium)
            .padding(.top, Spacing.medium)
            .padding(.bottom, Spacing.xSmall)
            .accessibilityIdentifier("chat.composer")
            HStack(spacing: Spacing.hairline) {
                addMenu
                Spacer(minLength: .zero)
                // Offered the row's free width first, so its name shortens only when there is no more.
                ModelPicker(model: model).layoutPriority(1)
                if let usage = model.composer.usage, usage.level != .normal {
                    ContextRing(usage: usage, toolTokens: model.composer.tools?.tokensEachMessage)
                }
                if let voice, !model.isStreaming {
                    MicButton(voice: voice, openSettings: openSettings) { Task { await voice.start(into: model) } }
                }
                trailing
            }
            .padding(.horizontal, Spacing.small)
            .padding(.bottom, Spacing.small)
        }
        .floatingSurface(cornerRadius: Radius.composer, highlighted: isDropTarget)
        .clickArea(clickArea)
        .onClick(outside: clickArea, isActive: model.picker.isShown, perform: model.picker.close)
        .onAppear { model.picker.onOutcome = finish }
        .contentShape(.rect)
        // The arrow everywhere but the words.
        .pointerStyle(.default)
        .onTapGesture { focused = true }
        .fileImporter(
            isPresented: $isPickingFile, allowedContentTypes: filePick?.types(model.composer.attach) ?? [.item],
            allowsMultipleSelection: filePick?.isAttach ?? false
        ) { result in
            guard case .success(let urls) = result, let pick = filePick else { return }
            switch pick {
            case .attach: attach(urls)
            case .importMeeting(let transcript):
                if let url = urls.first { Task { await model.importMeeting(url, transcript: transcript) } }
            }
        }
        .quickLookPreview($preview)
        .dropDestination(for: URL.self) { urls, _ in
            attach(urls)
            return !urls.isEmpty
        } isTargeted: {
            isDropTarget = $0
        }
        .onGeometryChange(for: CGFloat.self) {
            $0.size.height
        } action: {
            boxHeight = $0
        }
        // Over the box's own click area, which ends at its edge: the list lies outside it and takes its own clicks.
        .overlay(alignment: pickerEdge == .top ? .top : .bottom) { picker }
    }

    /// The pill in the box's place, on the same surface; Esc cancels.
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
        .background {
            Button(action: voice.cancel) { EmptyView() }
                .buttonStyle(.plain)
                .keyboardShortcut(.cancelAction)
                .accessibilityHidden(true)
        }
    }

    /// The page's room for what "@" offers, less the gap off the box and one off the page's edge.
    private var pickerRoom: CGFloat {
        let room = ComposerPage.roomBesideComposer(
            pageHeight: pageHeight, composerHeight: boxHeight, bottomGap: ChatView.composerGap,
            isDocked: pickerEdge == .top)
        return max(room - Spacing.small * 2, 0)
    }

    /// What "@" offers, floating off the box's edge so the box never moves; one crossfade as it opens or closes.
    private var picker: some View {
        ZStack {
            if model.picker.isShown {
                ReferencePicker(model: model.picker, room: pickerRoom, openSettings: openSettings)
                    .clickArea(clickArea)
                    .transition(.opacity)
            }
        }
        .alignmentGuide(pickerEdge == .top ? .top : .bottom) { size in
            pickerEdge == .top ? size[.bottom] + Spacing.small : size[.top] - Spacing.small
        }
        .motion(Motion.standard, value: model.picker.isShown)
    }

    /// Return takes what the picker highlights, or sends; the other keys are the picker's while it is up.
    private func take(_ key: TokenFieldKey) -> Bool {
        guard key == .accept else { return model.picker.take(key) }
        if !voiceUp { model.picker.accept(otherwise: model.send) }
        return true
    }

    private func finish(_ outcome: ReferencePickerViewModel.Outcome) {
        switch outcome {
        case .insert(let token, let range): editor.insert(token, replacing: range)
        case .setUp(let pane): openSettings(pane)
        }
    }

    /// What a token's menu offers: its page, or a file's Quick Look and how it is sent.
    private func menu(of item: ShownReference, remove: @escaping @MainActor () -> Void) -> [MenuEntry] {
        let reference = item.sent.reference
        if reference.kind == .file { return menu(ofFile: reference.id, name: reference.label, remove: remove) }
        let open = item.destination.map { destination in
            MenuEntry.action(String(localized: "Open")) { openDestination(destination) }
        }
        return [open, open == nil ? nil : .divider, removal(remove)].compactMap(\.self)
    }

    private func menu(ofFile path: String, name: String, remove: @escaping @MainActor () -> Void) -> [MenuEntry] {
        let look = MenuEntry.action(String(localized: "Quick Look")) { preview = model.fileURL(of: path) }
        guard let options = model.composer.attach, options.canLookUp, options.isDocument(name) else {
            return [look, .divider, removal(remove)]
        }
        let whole = MenuEntry.toggle(
            String(localized: "Send Whole"), detail: String(localized: "Off, it is looked up as needed"),
            isOn: model.isSentWhole(path)
        ) { model.setSentWhole(path, $0) }
        return [look, .section(String(localized: "How It’s Sent")), whole, .divider, removal(remove)]
    }

    private func removal(_ remove: @escaping @MainActor () -> Void) -> MenuEntry {
        .action(String(localized: "Remove"), run: remove)
    }

    /// Files go beside the words, and the caret back among them.
    private func attach(_ urls: [URL]) {
        model.attach(urls)
        focused = true
    }

    private func openPicker(_ pick: FilePick) {
        filePick = pick
        isPickingFile = true
    }

    private func attachScreenshot(_ window: ScreenCapture.Window?) {
        Task { await model.attachScreenshot(window) }
    }

    private var addMenu: some View {
        AddMenu(
            composer: model.composer, isRecording: recorder.meetingId != nil,
            addContext: { editor.start("@") }, upload: { openPicker(.attach) },
            screenshot: attachScreenshot, importMeeting: { openPicker(.importMeeting(transcript: $0)) },
            record: onRecord, openSettings: openSettings)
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
