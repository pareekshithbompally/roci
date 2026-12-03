import SwiftUI

/// A display formula, centred and scrolling sideways when wide; its LaTeX as code when it doesn't parse.
struct MathBlockView: View {
    let latex: String
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        if let image = MathRenderer.image(
            latex: latex, fontSize: Typography.displayMathSize, inline: false, dark: colorScheme == .dark)
        {
            ScrollView(.horizontal) {
                Image(nsImage: image)
                    .accessibilityLabel(latex)
            }
            .frame(maxWidth: .infinity)
        } else {
            CodeBlockView(language: "latex", code: latex)
        }
    }
}
