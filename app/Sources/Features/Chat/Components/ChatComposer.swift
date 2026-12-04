import Client
import SwiftUI
import UI
import UniformTypeIdentifiers

/// The message box. Files picked with + or dropped on it ride above the text; Return sends, Shift-Return adds a line.
/// Under the text: +, the model and thinking menus; at the end Stop while a reply streams, Send when there is text, the
/// red Record dot when there isn't.
struct ChatComposer: View {
    @Bindable var model: ChatViewModel
    @FocusState.Binding var focused: Bool
    let recorder: RecorderState
    let onRecord: () -> Void
    @State private var isPickingFiles = false
    @State private var isDropTarget = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if !model.attachments.isEmpty {
                attachments
                    .padding(.horizontal, Spacing.medium)
                    .padding(.top, Spacing.medium)
            }
            TextField(String(localized: "Type @ to add meeting context"), text: $model.draft, axis: .vertical)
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

    private var attachments: some View {
        ScrollView(.horizontal) {
            HStack(spacing: Spacing.small) {
                ForEach(model.attachments, id: \.path) { attachment in
                    HStack(spacing: Spacing.xSmall) {
                        Image(systemName: attachment.mediaType.hasPrefix("image/") ? "photo" : "doc")
                        Text(attachment.filename).lineLimit(1)
                        Button("Remove", systemImage: "xmark") { model.removeAttachment(attachment) }
                            .labelStyle(.iconOnly)
                            .buttonStyle(.plain)
                    }
                    .font(Typography.callout)
                    .foregroundStyle(Palette.secondaryText)
                    .padding(.horizontal, Spacing.small)
                    .padding(.vertical, Spacing.xSmall)
                    .background(Palette.fill, in: .capsule)
                }
            }
        }
        .scrollIndicators(.never)
    }

    @ViewBuilder private var trailing: some View {
        if model.isStreaming {
            RoundButton(systemImage: "stop.fill", tint: Palette.primaryText, help: String(localized: "Stop")) {
                model.stopReply()
            }
            .keyboardShortcut(".", modifiers: .command)
        } else if model.canSend {
            RoundButton(systemImage: "arrow.up", tint: Palette.copper, filled: true, help: String(localized: "Send")) {
                model.send()
            }
            .accessibilityIdentifier("chat.send")
        } else {
            let recording = recorder.meetingId != nil
            RoundButton(
                systemImage: recording ? "stop.fill" : "circle.fill", tint: Palette.recording,
                help: recording ? String(localized: "Stop recording") : String(localized: "Record a meeting"),
                action: onRecord)
        }
    }
}
