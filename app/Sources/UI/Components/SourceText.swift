import SwiftUI

/// Source text to read, not edit: monospaced, selectable and scrolling, on the surface `SourceEditor` edits on.
public struct SourceText: View {
    private let text: String

    public init(_ text: String) { self.text = text }

    public var body: some View {
        ScrollView {
            Text(text)
                .font(Typography.code)
                .foregroundStyle(Palette.primaryText)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(Spacing.small)
        .background(Palette.raised, in: .rect(cornerRadius: Radius.card))
    }
}

#Preview("Source text", traits: .fixedLayout(width: Layout.sheetWidth, height: Layout.previewShort)) {
    SourceText("Goal\nShow what this week settled.\n\nSteps\n1. Read this week’s meetings.")
        .padding(Spacing.large)
        .background(Palette.page)
}
