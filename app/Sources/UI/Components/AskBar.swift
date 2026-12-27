#if os(iOS)
    import SwiftUI

    /// Home's bottom bar: a field that opens a new chat, and one round button beside it.
    public struct AskBar<Action: View>: View {
        private let prompt: String
        private let onAsk: () -> Void
        private let action: Action

        public init(_ prompt: String, onAsk: @escaping () -> Void, @ViewBuilder action: () -> Action) {
            self.prompt = prompt
            self.onAsk = onAsk
            self.action = action()
        }

        public var body: some View {
            FieldBar {
                Button(action: onAsk) {
                    Text(prompt)
                        .font(Typography.body)
                        .foregroundStyle(Palette.secondaryText)
                        .lineLimit(1)
                        .modifier(BarField())
                }
                .buttonStyle(.plain)
            } action: {
                action
            }
        }
    }

    #Preview("Ask bar") {
        List { Text("Launch checklist") }
            .safeAreaBar(edge: .bottom) {
                AskBar("Ask Roci") {
                } action: {
                    RoundButton(systemImage: "mic", role: .overlay, size: .bar, help: "Dictate") {}
                }
            }
    }
#endif
