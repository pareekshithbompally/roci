import SwiftUI
import UI

/// The model's thinking: a quiet row that opens and closes on one click anywhere on it. While the model thinks it
/// shimmers and shows its latest line; its text reads as an aside.
struct ReasoningBlock: View {
    let text: String
    let isActive: Bool
    @Binding var isOpen: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            Button {
                withAnimation(Motion.quick) { isOpen.toggle() }
            } label: {
                HStack(spacing: Spacing.xSmall) {
                    Image(systemName: "chevron.right")
                        .font(Typography.caption.weight(.semibold))
                        .rotationEffect(.degrees(isOpen ? 90 : 0))
                    if isActive {
                        ShimmerText(String(localized: "Thinking…"))
                    } else {
                        Text("Thought")
                    }
                    Spacer(minLength: 0)
                }
                .font(Typography.body)
                .foregroundStyle(Palette.secondaryText)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityValue(isOpen ? String(localized: "Open") : String(localized: "Closed"))
            if isOpen {
                MarkdownView(text, style: .aside)
                    .padding(.leading, Spacing.large)
                    .transition(.opacity)
            } else if isActive, let latest = latestLine {
                Text(latest)
                    .font(Typography.callout)
                    .foregroundStyle(Palette.tertiaryText)
                    .lineLimit(1)
                    .padding(.leading, Spacing.large)
            }
        }
    }

    /// The last line it wrote, without Markdown marks.
    private var latestLine: String? {
        text.split(separator: "\n").last.map { $0.replacingOccurrences(of: "**", with: "") }
    }
}
