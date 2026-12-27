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

    /// The row is up in this chat's composer (only the chat that started the dictation shows it).
    private var voiceUp: Bool { voice?.isShowing(in: model) == true }

    var body: some View {
        box
            #if os(macOS)
                .onChange(of: voice?.speech.saving.failure) { _, failure in
                    if let failure { model.show(failure: failure) }
                }
            #endif
            .onChange(of: focused) { _, now in
                if now, voiceUp { focused = false }
                if !now { model.picker.close() }
            }
            .onDisappear { model.picker.close() }
    }

    /// At the bottom, the conversation over it; else centred on the landing.
    private var isDocked: Bool { pickerEdge == .top }

    /// Its text and controls, or the voice row while dictating; focus leaves it for voice and comes back after.
    private var box: some View {
        ComposerBox(
            isVoice: voiceUp, isDocked: isDocked, isHighlighted: isDropTarget,
            landsWords: !isTalking && voice?.landsInBox == true, opensAtOnce: !isTalking && voice?.hasSent == true,
            row: voice.map(row), words: voice.flatMap(spokenWords),
            onClose: { focused = false }, onOpen: takeFocus, contents: contents
        )
        .clickArea(clickArea)
        .onClick(outside: clickArea, isActive: model.picker.isShown, perform: model.picker.close)
        #if os(iOS)
            // A tap outside the box puts the keyboard down.
            .onClick(outside: clickArea, isActive: focused) { focused = false }
        #endif
        .onAppear { model.picker.onOutcome = finish }
        .contentShape(.rect)
        // The arrow everywhere but the words.
        .arrowPointer()
        .onTapGesture { if !voiceUp { focused = true } }
        .fileImporter(
            isPresented: $isPickingFile, allowedContentTypes: filePick?.types(model.composer.attach) ?? [.item],
            allowsMultipleSelection: filePick?.isAttach ?? false
        ) { result in
            guard case .success(let urls) = result, let pick = filePick else { return }
            switch pick {
            #if os(iOS)
                case .attach: attach(PickedFiles.copy(urls))
            #else
                case .attach: attach(urls)
            #endif
            case .importMeeting(let transcript):
                if let url = urls.first { Task { await model.importMeeting(url, transcript: transcript) } }
            }
        }
        .quickLookPreview($preview)
        .dropDestination(for: URL.self) { urls, _ in
            guard !voiceUp else { return false }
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
        .overlay(alignment: isDocked ? .top : .bottom) { picker }
    }

    /// Voice has left the box. An iPhone's keyboard comes up only for words to go on with.
    private func takeFocus() {
        #if os(macOS)
            focused = true
        #else
            focused = !model.draft.isEmpty
        #endif
    }

    private func contents(showsText: Bool) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            if !model.attachments.isEmpty || !model.attached.isEmpty {
                ComposerChips(model: model, fileMenu: menu(ofFile:name:remove:))
                    .padding(.horizontal, Spacing.medium)
                    .padding(.top, Spacing.medium)
            }
            #if os(iOS)
                ComposerRows(isOneLine: isResting) {
                    addMenu
                    field(showsText: showsText)
                        .frame(minHeight: isResting ? nil : Layout.composerMinText, alignment: .topLeading)
                    HStack(spacing: Spacing.hairline) { controls }
                        .opacity(isResting ? 0 : 1)
                        .allowsHitTesting(!isResting)
                        .accessibilityHidden(isResting)
                    HStack(spacing: Spacing.hairline) {
                        mic
                        trailing
                    }
                }
                .motion(Motion.standard, value: isResting)
            #else
                field(showsText: showsText)
                    .frame(minHeight: Layout.composerMinText, alignment: .topLeading)
                    .padding(.horizontal, Spacing.medium)
                    .padding(.top, Spacing.medium)
                    .padding(.bottom, Spacing.xSmall)
                HStack(spacing: Spacing.hairline) {
                    addMenu
                    Spacer(minLength: .zero)
                    controls
                    trailing
                }
                .padding(.horizontal, Spacing.small)
                .padding(.bottom, Spacing.small)
            #endif
        }
    }

    #if os(iOS)
        /// Nothing typed or added and no keyboard: the box is one line until it is tapped.
        private var isResting: Bool { !focused && isEmpty }
    #endif

    private var isEmpty: Bool { model.draft.isEmpty && model.attachments.isEmpty && model.attached.isEmpty }

    private func field(showsText: Bool) -> some View {
        TokenField(
            model.placeholder, text: $model.draft, word: Bindable(model.picker).word, isFocused: $focused,
            editor: editor, catchesTyping: !voiceUp, onClick: model.picker.reopen, onKey: take
        ) { token, remove in
            ShownReference(token).map { menu(of: $0, remove: remove) } ?? []
        }
        .opacity(showsText ? 1 : 0)
        .accessibilityIdentifier("chat.composer")
    }

    /// The model, and what else stands before Send.
    @ViewBuilder private var controls: some View {
        // Offered the row's free width first, so its name shortens only when there is no more.
        ModelPicker(model: model).layoutPriority(1)
        if let usage = model.composer.usage, usage.level != .normal {
            ContextRing(usage: usage, toolTokens: model.composer.tools?.tokensEachMessage)
        }
        #if os(macOS)
            mic
            if let voice, voice.canConverse, !model.isStreaming {
                Button(VoiceCopy.converse, systemImage: "waveform", action: converse)
                    .labelStyle(.iconOnly)
                    .buttonStyle(.chip)
                    .help(VoiceCopy.converse)
                    .accessibilityIdentifier("chat.converse")
            }
        #endif
    }

    @ViewBuilder private var mic: some View {
        if let voice, !model.isStreaming {
            MicButton(voice: voice, openSettings: openSettings) { Task { await voice.start(into: model) } }
        }
    }

    private func converse() {
        guard let voice else { return }
        Task { await voice.converse(in: model) }
    }

    private var isTalking: Bool { voice?.conversation.isOn(in: model) == true }

    private func row(_ voice: VoiceViewModel) -> VoicePill {
        guard !isTalking else { return voice.conversation.row }
        return VoicePill(
            phase: voice.phase, levels: voice.levels, label: voice.label, words: VoiceCopy.words,
            onCancel: voice.cancel, onStop: { voice.stop(.box) },
            onSend: model.isStreaming ? nil : { voice.stop(.send) })
    }

    /// The words over the row, or what must be said there; nil while there is neither.
    private func spokenWords(_ voice: VoiceViewModel) -> SpokenWords? {
        guard !isTalking else { return voice.conversation.spokenWords }
        guard voice.hasWords || voice.notice != nil else { return nil }
        return SpokenWords(
            given: voice.typed, committed: voice.message, tentative: voice.tentative,
            isOver: voice.phase != .starting && voice.phase != .recording, notice: voice.notice)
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

    private var addMenu: some View {
        AddMenu(
            model: model, isRecording: recorder.meetingId != nil,
            addContext: { editor.start("@") }, upload: { openPicker(.attach) },
            importMeeting: { openPicker(.importMeeting(transcript: $0)) }, record: onRecord, openSettings: openSettings)
    }

    /// One round button: Stop while a reply streams, else Send, greyed until there is something to send; an iPhone's
    /// talks while the box is empty.
    private var trailing: some View {
        let action = action
        return RoundButton(
            systemImage: action.symbol, role: action == .stop ? .secondary : .primary, help: action.help,
            action: perform(action)
        )
        .keyboardShortcut(action == .stop ? KeyboardShortcut(".", modifiers: .command) : nil)
        .disabled(!isEnabled(action))
        .accessibilityIdentifier(action.identifier)
    }

    private var action: ComposerAction {
        #if os(macOS)
            let canTalk = false
        #else
            let canTalk = voice?.canConverse == true
        #endif
        return ComposerAction(isStreaming: model.isStreaming, isEmpty: isEmpty, canTalk: canTalk)
    }

    private func perform(_ action: ComposerAction) -> () -> Void {
        switch action {
        case .stop: model.stopReply
        case .talk: converse
        case .send: model.send
        }
    }

    private func isEnabled(_ action: ComposerAction) -> Bool {
        switch action {
        case .stop: true
        case .talk: model.canAskNow
        case .send: model.canSend
        }
    }
}

extension ComposerAction {
    fileprivate var symbol: String {
        switch self {
        case .stop: "stop.fill"
        case .talk: "waveform"
        case .send: "arrow.up"
        }
    }

    fileprivate var help: String {
        switch self {
        case .stop: String(localized: "Stop")
        case .talk: VoiceCopy.converse
        case .send: String(localized: "Send")
        }
    }

    fileprivate var identifier: String {
        switch self {
        case .stop: "chat.stop"
        case .talk: "chat.converse"
        case .send: "chat.send"
        }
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
