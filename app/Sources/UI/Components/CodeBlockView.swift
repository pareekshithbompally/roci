import AppKit
import SwiftUI

/// A code block, as the old app framed it: a slim header (its language at the leading edge, Copy at the trailing edge,
/// shown on hover) over the code in monospace, which scrolls sideways.
struct CodeBlockView: View {
    let language: String?
    let code: String
    @State private var isHovered = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(language ?? "")
                    .font(Typography.label)
                    .foregroundStyle(Palette.tertiaryText)
                Spacer()
                CopyButton(code)
                    .opacity(isHovered ? 1 : 0)
            }
            .padding(.leading, Spacing.medium)
            .padding(.trailing, Spacing.xSmall)
            .frame(minHeight: Control.small)
            Divider()
            ScrollView(.horizontal) {
                Text(code)
                    .font(Typography.code)
                    .lineSpacing(Typography.codeLineSpacing)
                    .foregroundStyle(Palette.primaryText)
                    .padding(.horizontal, Spacing.medium)
                    .padding(.vertical, Spacing.small)
            }
            .scrollIndicators(.automatic)
        }
        .background(Palette.raised, in: .rect(cornerRadius: Radius.block))
        .clipShape(.rect(cornerRadius: Radius.block))
        .onHover { isHovered = $0 }
    }
}

#Preview("Code block") {
    CodeBlockView(language: "swift", code: "let answer = 42\nprint(answer)")
        .frame(width: Layout.chatColumn)
        .padding(Spacing.large)
        .background(Palette.page)
}
