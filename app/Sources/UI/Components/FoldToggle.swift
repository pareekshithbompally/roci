import SwiftUI

/// Show more ⌄ under long text, and Show less ⌃ once it is unfolded.
struct FoldToggle: View {
    @Binding var isExpanded: Bool

    var body: some View {
        Button {
            isExpanded.toggle()
        } label: {
            HStack(spacing: Spacing.compact) {
                Text(isExpanded ? String(localized: "Show less") : String(localized: "Show more"))
                Image(systemName: isExpanded ? "chevron.up" : "chevron.down")
            }
            .font(Typography.callout)
        }
        .buttonStyle(.textLink)
    }
}

#Preview("Fold toggle") {
    @Previewable @State var isExpanded = false
    FoldToggle(isExpanded: $isExpanded)
        .padding(Spacing.large)
        .background(Palette.page)
}
