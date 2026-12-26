import SwiftUI

/// A display formula, centred and scrolling sideways when wide; its LaTeX as code when it doesn't parse.
struct MathBlockView: View {
    let latex: String
    @Environment(\.colorScheme) private var colorScheme
    @ScaledMetric(relativeTo: .title2) private var fontSize = Typography.displayMathSize

    var body: some View {
        if let image = MathRenderer.image(
            latex: latex, fontSize: fontSize, inline: false, dark: colorScheme == .dark)
        {
            ViewThatFits(in: .horizontal) {
                Image(platform: image).frame(maxWidth: .infinity)
                ScrollView(.horizontal) { Image(platform: image) }.sideScrollFade()
            }
            .accessibilityLabel(latex)
        } else {
            CodeBlockView(language: "latex", code: latex)
        }
    }
}

#Preview("Formula") {
    VStack(spacing: Spacing.large) {
        MathBlockView(latex: "\\int_0^1 x^2\\,dx = \\frac{1}{3}")
        MathBlockView(latex: "\\frac{a}{")
    }
    .frame(width: Layout.chatColumn)
    .padding(Spacing.large)
    .background(Palette.page)
}
