import SwiftUI
import UI

/// The model's thinking: "Thinking…" with its latest lines while it streams, folded once the answer starts.
struct ReasoningBlock: View {
    let text: String
    let isActive: Bool
    @State private var expanded = false

    var body: some View {
        DisclosureGroup(isExpanded: $expanded) {
            Text(text)
                .font(Typography.callout)
                .foregroundStyle(Palette.secondaryText)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        } label: {
            if isActive {
                VStack(alignment: .leading, spacing: Spacing.xSmall) {
                    ShimmerText(String(localized: "Thinking…"))
                    if !expanded {
                        Text(text.split(separator: "\n").suffix(2).joined(separator: " "))
                            .font(Typography.caption)
                            .foregroundStyle(Palette.tertiaryText)
                            .lineLimit(2)
                    }
                }
            } else {
                Text("Thought").foregroundStyle(Palette.secondaryText)
            }
        }
        .font(Typography.callout)
    }
}
