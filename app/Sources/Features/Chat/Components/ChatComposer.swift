import Client
import SwiftUI
import UI
import UniformTypeIdentifiers

/// The message box. Files picked with + or dropped on it ride above the text; Return sends, Shift-Return adds a line.
/// Under the text: +, the model and thinking menus; at the end the mic, then Stop while a reply streams, Send when there
/// is text, the red Record dot when there isn't. While dictating, the voice pill stands in for the box.
struct ChatComposer: View {
    @Bindable var model: ChatViewModel
    @FocusState.Binding var focused: Bool
    let recorder: RecorderState
    let onRecord: () -> Void
    /// Dictation, where the window offers it; the mic shows only then.
    var voice: VoiceViewModel?
    @State private var isPickingFiles = false
    @State private var isDropTarget = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// The box never unmounts: while dictating it fades flat and the pill rises over it, the two crossing over on
    /// `Motion.Voice.soft…`. The caret comes back to the box once the pill has gone.
    var body: some View {
        let voiceUp = voice?.isActive == true
        box
            .opacity(voiceUp ? Motion.Voice.faded.opacity : Motion.Voice.settled.opacity)
            .allowsHitTesting(!voiceUp)
            .accessibilityHidden(voiceUp)
            .overlay(alignment: .bottom) {
                if let voice, voice.isActive {
                    pill(voice).transition(VoicePill.transition(exit: voice.exit, reduceMotion: reduceMotion))
                }
            }
            .animation(
                Motion.Voice.animation(
                    voiceUp ? Motion.Voice.softIn : Motion.Voice.softOut, reduceMotion: reduceMotion),
                value: voiceUp
            )
            .onChange(of: voiceUp) { _, up in
                if !up { focused = true }
            }
    }

    private var box: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !model.attachments.isEmpty {
                attachments
                    .padding(.horizontal, Spacing.medium)
                    .padding(.top, Spacing.medium)
            }
            TextField(model.placeholder, text: $model.draft, axis: .vertical)
                .textFieldStyle(.plain)
                .font(Typography.prose)
                .lineSpacing(Typography.proseLineSpacing)
                .lineLimit(1...Layout.composerMaxLines)
                .frame(minHeight: Layout.composerMinText, alignment: .topLeading)
                .padding(.horizontal, Spacing.medium)
                .padding(.top, Spacing.medium)
                .padding(.bottom, Spacing.xSmall)
                .focused($focused)
                .onKeyPress(.return, phases: .down) { press in
                    guard !press.modifiers.contains(.shift) else { return .ignored }
                    model.send()
                    return .handled
                }
                .accessibilityIdentifier("chat.composer")
            HStack(spacing: Spacing.hairline) {
                Button(String(localized: "Add files"), systemImage: "plus") { isPickingFiles = true }
                    .labelStyle(.iconOnly)
                    .buttonStyle(.chip)
                    .help(String(localized: "Add files"))
                ModelPicker(model: model)
                if model.selectedChoice?.profile?.reasoning == true { ThinkingPicker(model: model) }
                Spacer()
                if let voice, !model.isStreaming {
                    Button(VoiceCopy.voice, systemImage: "mic") { Task { await voice.start(into: model) } }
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
        .background(Palette.bar, in: .rect(cornerRadius: Radius.composer))
        .background(.ultraThinMaterial, in: .rect(cornerRadius: Radius.composer))
        .overlay(
            RoundedRectangle(cornerRadius: Radius.composer)
                .strokeBorder(isDropTarget ? Palette.copper : Palette.shadowRing)
        )
        .shadow(color: Palette.shadow, radius: Spacing.snug, y: Spacing.hairline)
        .contentShape(.rect)
        .onTapGesture { focused = true }
        .fileImporter(isPresented: $isPickingFiles, allowedContentTypes: [.item], allowsMultipleSelection: true) {
            if case .success(let urls) = $0 { model.attach(urls) }
        }
        .dropDestination(for: URL.self) { urls, _ in
            model.attach(urls)
            return !urls.isEmpty
        } isTargeted: {
            isDropTarget = $0
        }
    }

    /// The pill, on the page's ground so a conversation behind it never shows through its words; Esc cancels.
    private func pill(_ voice: VoiceViewModel) -> some View {
        TimelineView(.periodic(from: voice.startedAt ?? .now, by: VoiceViewModel.clockTick)) { context in
            VoicePill(
                phase: voice.phase, bands: voice.bands, committed: voice.committed, tentative: voice.tentative,
                liveLost: voice.liveLost, elapsed: voice.elapsed(at: context.date), label: voice.label,
                words: VoiceCopy.words, onCancel: voice.cancel, onStop: { voice.stop(.box) },
                onSend: model.isStreaming ? nil : { voice.stop(.send) })
        }
        .background(Palette.page)
        .background {
            Button(action: voice.cancel) { EmptyView() }
                .buttonStyle(.plain)
                .keyboardShortcut(.cancelAction)
                .accessibilityHidden(true)
        }
    }

    private var attachments: some View {
        ScrollView(.horizontal) {
            HStack(spacing: Spacing.small) {
                ForEach(model.attachments, id: \.path) { attachment in
                    ContextChip(
                        attachment.filename, systemImage: attachment.mediaType.hasPrefix("image/") ? "photo" : "doc"
                    ) { model.removeAttachment(attachment) }
                }
            }
        }
        .scrollIndicators(.never)
    }

    /// One round button that changes what it does in place: Stop while a reply streams, Send once there is text, Record
    /// (or stop recording) when there isn't.
    private var trailing: some View {
        let end = endAction
        return RoundButton(
            systemImage: end.symbol, tint: end.tint, filled: end.filled, help: end.help, action: end.action
        )
        .keyboardShortcut(model.isStreaming ? KeyboardShortcut(".", modifiers: .command) : nil)
        .accessibilityIdentifier(end.id)
    }

    private var endAction: (symbol: String, tint: Color, filled: Bool, help: String, id: String, action: () -> Void) {
        if model.isStreaming {
            return ("stop.fill", Palette.primaryText, false, String(localized: "Stop"), "chat.stop", model.stopReply)
        }
        if model.canSend {
            return ("arrow.up", Palette.copper, true, String(localized: "Send"), "chat.send", model.send)
        }
        let recording = recorder.meetingId != nil
        return (
            recording ? "stop.fill" : "circle.fill", Palette.recording, false,
            recording ? String(localized: "Stop recording") : String(localized: "Record a meeting"), "chat.record",
            onRecord
        )
    }
}
