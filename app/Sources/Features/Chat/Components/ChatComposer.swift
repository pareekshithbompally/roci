import Client
import SwiftUI
import UI

/// The message box: Return sends, Shift-Return adds a line. Beside it the model and thinking pickers, and Send or
/// Stop.
struct ChatComposer: View {
    @Bindable var model: ChatViewModel
    @FocusState.Binding var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            TextField("Ask anything", text: $model.draft, axis: .vertical)
                .textFieldStyle(.plain)
                .lineLimit(1...10)
                .focused($focused)
                .onKeyPress(.return, phases: .down) { press in
                    guard !press.modifiers.contains(.shift) else { return .ignored }
                    model.send()
                    return .handled
                }
                .accessibilityIdentifier("chat.composer")
            HStack(spacing: Spacing.small) {
                ModelPicker(model: model)
                if model.selectedChoice?.profile?.reasoning == true {
                    Picker("Thinking", selection: $model.reasoningEffort) {
                        Text("Default").tag(ReasoningEffort.providerDefault)
                        Text("Off").tag(ReasoningEffort.none)
                        Text("Low").tag(ReasoningEffort.low)
                        Text("Medium").tag(ReasoningEffort.medium)
                        Text("High").tag(ReasoningEffort.high)
                        Text("Max").tag(ReasoningEffort.max)
                    }
                    .fixedSize()
                }
                Spacer()
                if model.isStreaming {
                    Button("Stop", systemImage: "stop.fill") { model.stopReply() }
                        .keyboardShortcut(".", modifiers: .command)
                } else {
                    Button("Send", systemImage: "arrow.up") { model.send() }
                        .disabled(!model.canSend)
                        .accessibilityIdentifier("chat.send")
                }
            }
            .labelStyle(.iconOnly)
            .controlSize(.regular)
        }
        .padding(Spacing.medium)
        .glassEffect(.regular, in: .rect(cornerRadius: Radius.card))
    }
}
