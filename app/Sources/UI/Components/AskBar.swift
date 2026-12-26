#if os(iOS)
    import SwiftUI

    /// Home's bottom bar: a field that opens a new chat, and the one copper button beside it.
    public struct AskBar<Action: View>: View {
        private let prompt: String
        private let onAsk: () -> Void
        private let action: Action
        @ScaledSize(limit: Layout.controlGrowth) private var height = Control.bar

        public init(_ prompt: String, onAsk: @escaping () -> Void, @ViewBuilder action: () -> Action) {
            self.prompt = prompt
            self.onAsk = onAsk
            self.action = action()
        }

        public var body: some View {
            HStack(spacing: Spacing.medium) {
                Button(action: onAsk) {
                    Text(prompt)
                        .font(Typography.body)
                        .foregroundStyle(Palette.secondaryText)
                        .lineLimit(1)
                        .padding(.horizontal, Spacing.roomy)
                        .frame(maxWidth: .infinity, minHeight: height, alignment: .leading)
                        .glassEffect(.regular.interactive(), in: .capsule)
                        .contentShape(.capsule)
                }
                .buttonStyle(.plain)
                action
            }
            .padding(.horizontal, Spacing.xLarge)
            .padding(.vertical, Spacing.small)
        }
    }

    #Preview("Ask bar") {
        List { Text("Launch checklist") }
            .safeAreaBar(edge: .bottom) {
                AskBar("Ask Roci") {
                } action: {
                    RoundButton(systemImage: "mic", role: .copper, size: .bar, help: "Dictate") {}
                }
            }
    }
#endif
